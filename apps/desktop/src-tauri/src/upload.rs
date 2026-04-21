use std::{
    fs::File as StdFile,
    io::{BufReader as StdBufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
};

use hex::encode as hex_encode;
use reqwest::Body;
use sha2::{Digest, Sha256};
use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, FilePath};
use tempfile::NamedTempFile;
use tokio::{fs::File, io::BufReader as TokioBufReader};
use tokio_util::io::ReaderStream;

use crate::http::{
    build_http_client, extract_backend_error_message, format_reqwest_transport_error,
    post_auth_request, post_java_artifact_resolve_request,
};
use crate::io::{HashingWriter, UploadProgressReader};
use crate::types::{
    AuthRequestLogin, AuthRequestRegister, BackendJavaArtifactResponse, ClientAuthResponse,
    ClientJavaArtifactResolveInput, ClientJavaArtifactResolveResponse,
    ClientJavaArtifactUploadResponse, CompressedJarArtifact, HashedJarArtifact,
    PreparedArtifactUpload, ResolvedArtifactCandidate, ResolvedArtifactHash, SelectedJarFile,
    UploadProgressEvent, UploadedArtifactKind,
};
use crate::util::{compression_ratio, emit_upload_event, format_bytes};

#[tauri::command]
pub(crate) async fn register_user(
    backend_url: String,
    username: String,
    email: String,
    password: String,
) -> Result<ClientAuthResponse, String> {
    let payload = AuthRequestRegister {
        username,
        email,
        password,
    };
    post_auth_request(&backend_url, "register", &payload).await
}

#[tauri::command]
pub(crate) async fn login_user(
    backend_url: String,
    identifier: String,
    password: String,
) -> Result<ClientAuthResponse, String> {
    let payload = AuthRequestLogin {
        identifier,
        password,
    };
    post_auth_request(&backend_url, "login", &payload).await
}

#[tauri::command]
pub(crate) async fn pick_entry_jar(app: AppHandle) -> Result<Option<SelectedJarFile>, String> {
    pick_single_file(app, UploadedArtifactKind::JavaArchive).await
}

#[tauri::command]
pub(crate) async fn pick_classpath_jars(app: AppHandle) -> Result<Vec<SelectedJarFile>, String> {
    pick_multiple_files(app, UploadedArtifactKind::JavaArchive).await
}

#[tauri::command]
pub(crate) async fn pick_native_jars(app: AppHandle) -> Result<Vec<SelectedJarFile>, String> {
    pick_multiple_files(app, UploadedArtifactKind::NativeLibrary).await
}

#[tauri::command]
pub(crate) async fn resolve_java_artifacts(
    app: AppHandle,
    backend_url: String,
    token: String,
    token_type: String,
    artifacts: Vec<ClientJavaArtifactResolveInput>,
) -> Result<Vec<ClientJavaArtifactResolveResponse>, String> {
    if artifacts.is_empty() {
        return Ok(Vec::new());
    }

    let mut resolved = Vec::with_capacity(artifacts.len());
    for artifact in artifacts {
        let artifact_kind = UploadedArtifactKind::from_input(&artifact.artifact_kind)?;
        let path = PathBuf::from(&artifact.file_path);
        let selected = build_selected_artifact_file(&path, artifact_kind)?;
        let hashed = hash_artifact_for_upload(
            app.clone(),
            &artifact.upload_id,
            &path,
            &selected.file_name,
            artifact_kind,
        )
        .await?;

        emit_upload_event(
            &app,
            UploadProgressEvent {
                upload_id: artifact.upload_id.clone(),
                stage: "checking".to_owned(),
                bytes_processed: hashed.size_bytes,
                total_bytes: hashed.size_bytes,
                message: format!(
                    "{} 的 SHA-256 已上报，正在确认是否需要上传",
                    selected.file_name
                ),
                sha256: Some(hashed.sha256.clone()),
                compressed_size_bytes: None,
                artifact_id: None,
                deduplicated: None,
                storage_encoding: None,
                compression_ratio: None,
            },
        );

        resolved.push(ResolvedArtifactCandidate {
            upload_id: artifact.upload_id,
            file_name: selected.file_name,
            artifact_kind,
            raw_sha256: hashed.sha256,
            raw_size_bytes: hashed.size_bytes,
        });
    }

    let backend_results =
        post_java_artifact_resolve_request(&backend_url, &token, &token_type, &resolved).await?;
    if backend_results.len() != resolved.len() {
        return Err(format!(
            "artifact resolve response size mismatch: expected {}, got {}",
            resolved.len(),
            backend_results.len()
        ));
    }

    let mut responses = Vec::with_capacity(resolved.len());
    for (resolved_item, backend_item) in resolved.into_iter().zip(backend_results) {
        if backend_item.sha256 != resolved_item.raw_sha256 {
            return Err(format!(
                "artifact resolve response hash mismatch for {}",
                resolved_item.file_name
            ));
        }

        if backend_item.upload_required {
            responses.push(ClientJavaArtifactResolveResponse {
                upload_id: resolved_item.upload_id,
                file_name: backend_item.file_name,
                sha256: backend_item.sha256,
                size_bytes: backend_item.size_bytes,
                artifact_kind: backend_item.artifact_kind,
                upload_required: true,
                artifact_id: None,
                deduplicated: false,
                storage_encoding: None,
                stored_size_bytes: None,
                compression_ratio: None,
            });
            continue;
        }

        let artifact = backend_item.artifact.ok_or_else(|| {
            format!(
                "artifact resolve response for {} is missing resolved artifact metadata",
                resolved_item.file_name
            )
        })?;
        let stored_size_bytes = artifact.stored_size_bytes;
        let compression_ratio_val =
            stored_size_bytes.map(|stored| compression_ratio(artifact.size_bytes, stored));

        emit_upload_event(
            &app,
            UploadProgressEvent {
                upload_id: resolved_item.upload_id.clone(),
                stage: "completed".to_owned(),
                bytes_processed: stored_size_bytes.unwrap_or(artifact.size_bytes),
                total_bytes: stored_size_bytes.unwrap_or(artifact.size_bytes),
                message: format!("已复用远端 artifact #{}", artifact.id),
                sha256: Some(artifact.sha256.clone()),
                compressed_size_bytes: stored_size_bytes,
                artifact_id: Some(artifact.id),
                deduplicated: Some(backend_item.deduplicated),
                storage_encoding: artifact.storage_encoding.clone(),
                compression_ratio: compression_ratio_val,
            },
        );

        responses.push(ClientJavaArtifactResolveResponse {
            upload_id: resolved_item.upload_id,
            file_name: artifact.file_name.clone(),
            sha256: artifact.sha256,
            size_bytes: artifact.size_bytes,
            artifact_kind: artifact.artifact_kind.unwrap_or_else(|| {
                resolved_item
                    .artifact_kind
                    .request_header_value()
                    .to_owned()
            }),
            upload_required: false,
            artifact_id: Some(artifact.id),
            deduplicated: backend_item.deduplicated,
            storage_encoding: artifact.storage_encoding,
            stored_size_bytes,
            compression_ratio: compression_ratio_val,
        });
    }

    Ok(responses)
}

#[tauri::command]
pub(crate) async fn upload_java_artifact(
    app: AppHandle,
    backend_url: String,
    upload_id: String,
    token: String,
    token_type: String,
    file_path: String,
    artifact_kind: String,
    resolved_sha256: Option<String>,
    resolved_size_bytes: Option<u64>,
) -> Result<ClientJavaArtifactUploadResponse, String> {
    match upload_java_artifact_inner(
        app.clone(),
        &backend_url,
        &upload_id,
        &token,
        &token_type,
        &file_path,
        &artifact_kind,
        resolved_sha256,
        resolved_size_bytes,
    )
    .await
    {
        Ok(response) => {
            emit_upload_event(
                &app,
                UploadProgressEvent {
                    upload_id,
                    stage: "completed".to_owned(),
                    bytes_processed: response.compressed_size_bytes,
                    total_bytes: response.compressed_size_bytes,
                    message: if response.deduplicated {
                        format!("已复用远端 artifact #{}", response.id)
                    } else {
                        format!("上传完成，artifact #{}", response.id)
                    },
                    sha256: Some(response.sha256.clone()),
                    compressed_size_bytes: Some(response.compressed_size_bytes),
                    artifact_id: Some(response.id),
                    deduplicated: Some(response.deduplicated),
                    storage_encoding: Some(response.storage_encoding.clone()),
                    compression_ratio: Some(response.compression_ratio),
                },
            );
            Ok(response)
        }
        Err(error) => {
            emit_upload_event(
                &app,
                UploadProgressEvent {
                    upload_id,
                    stage: "error".to_owned(),
                    bytes_processed: 0,
                    total_bytes: 0,
                    message: error.clone(),
                    sha256: None,
                    compressed_size_bytes: None,
                    artifact_id: None,
                    deduplicated: None,
                    storage_encoding: None,
                    compression_ratio: None,
                },
            );
            Err(error)
        }
    }
}

async fn pick_single_file(
    app: AppHandle,
    artifact_kind: UploadedArtifactKind,
) -> Result<Option<SelectedJarFile>, String> {
    let selected = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .add_filter(
                artifact_kind.picker_label(),
                artifact_kind.picker_extensions(),
            )
            .blocking_pick_file()
    })
    .await
    .map_err(|error| format!("failed to join file picker task: {error}"))?;

    selected
        .map(|path| resolve_selected_artifact_file(path, artifact_kind))
        .transpose()
}

async fn pick_multiple_files(
    app: AppHandle,
    artifact_kind: UploadedArtifactKind,
) -> Result<Vec<SelectedJarFile>, String> {
    let selected = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .add_filter(
                artifact_kind.picker_label(),
                artifact_kind.picker_extensions(),
            )
            .blocking_pick_files()
    })
    .await
    .map_err(|error| format!("failed to join file picker task: {error}"))?;

    match selected {
        Some(paths) => paths
            .into_iter()
            .map(|path| resolve_selected_artifact_file(path, artifact_kind))
            .collect::<Result<Vec<_>, _>>(),
        None => Ok(Vec::new()),
    }
}

async fn upload_java_artifact_inner(
    app: AppHandle,
    backend_url: &str,
    upload_id: &str,
    token: &str,
    token_type: &str,
    file_path: &str,
    artifact_kind: &str,
    resolved_sha256: Option<String>,
    resolved_size_bytes: Option<u64>,
) -> Result<ClientJavaArtifactUploadResponse, String> {
    let artifact_kind = UploadedArtifactKind::from_input(artifact_kind)?;
    let path = PathBuf::from(file_path);
    let selected = build_selected_artifact_file(&path, artifact_kind)?;
    let resolved_hash = match (resolved_sha256, resolved_size_bytes) {
        (Some(sha256), Some(size_bytes)) => Some(ResolvedArtifactHash { sha256, size_bytes }),
        (None, None) => None,
        _ => {
            return Err(format!(
                "resolved hash metadata for {} is incomplete",
                selected.file_name
            ))
        }
    };
    let prepared = prepare_artifact_for_upload(
        app.clone(),
        upload_id,
        &path,
        &selected.file_name,
        artifact_kind,
        resolved_hash,
    )
    .await?;

    emit_upload_event(
        &app,
        UploadProgressEvent {
            upload_id: upload_id.to_owned(),
            stage: "uploading".to_owned(),
            bytes_processed: 0,
            total_bytes: prepared.compressed_size_bytes,
            message: format!("压缩完成，准备上传 {} 的 zstd 文件", selected.file_name),
            sha256: Some(prepared.raw_sha256.clone()),
            compressed_size_bytes: Some(prepared.compressed_size_bytes),
            artifact_id: None,
            deduplicated: None,
            storage_encoding: Some("zstd".to_owned()),
            compression_ratio: Some(compression_ratio(
                prepared.raw_size_bytes,
                prepared.compressed_size_bytes,
            )),
        },
    );

    let client = build_http_client(crate::UPLOAD_TIMEOUT)?;
    let compressed_file = File::open(prepared.compressed_file.path())
        .await
        .map_err(|error| format!("failed to open compressed artifact for upload: {error}"))?;
    let progress_reader = UploadProgressReader::new(
        TokioBufReader::new(compressed_file),
        app,
        upload_id.to_owned(),
        prepared.compressed_size_bytes,
    );

    let backend_url = crate::normalize_backend_url(backend_url);
    let endpoint = format!("{backend_url}/api/developer/java-artifacts/upload");
    let response = client
        .post(&endpoint)
        .header("Authorization", format!("{token_type} {token}"))
        .header("Content-Type", artifact_kind.content_type_header())
        .header("Content-Encoding", "zstd")
        .header("x-artifact-kind", artifact_kind.request_header_value())
        .header("x-artifact-filename", &prepared.file_name)
        .header("x-artifact-sha256", &prepared.raw_sha256)
        .header("x-artifact-size", prepared.raw_size_bytes)
        .header("x-artifact-compressed-sha256", &prepared.compressed_sha256)
        .header("x-artifact-compressed-size", prepared.compressed_size_bytes)
        .header("Content-Length", prepared.compressed_size_bytes)
        .body(Body::wrap_stream(ReaderStream::new(progress_reader)))
        .send()
        .await
        .map_err(|error| {
            format_reqwest_transport_error(
                "failed to upload compressed artifact",
                &endpoint,
                &error,
            )
        })?;

    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|error| format!("failed to read artifact upload response: {error}"))?;

    if !status.is_success() {
        let message = extract_backend_error_message(&body);
        if message.is_empty() {
            return Err(format!("artifact upload failed with status {status}"));
        }
        return Err(format!(
            "artifact upload failed with status {status}: {message}"
        ));
    }

    let backend_response: BackendJavaArtifactResponse = serde_json::from_str(&body)
        .map_err(|error| format!("failed to decode artifact upload response: {error}"))?;
    let stored_size_bytes = backend_response
        .stored_size_bytes
        .unwrap_or(prepared.compressed_size_bytes);

    Ok(ClientJavaArtifactUploadResponse {
        id: backend_response.id,
        sha256: backend_response.sha256,
        size_bytes: backend_response.size_bytes,
        content_type: backend_response.content_type,
        file_name: backend_response.file_name,
        artifact_kind: backend_response
            .artifact_kind
            .unwrap_or_else(|| artifact_kind.request_header_value().to_owned()),
        created_at: backend_response.created_at,
        updated_at: backend_response.updated_at,
        deduplicated: backend_response.deduplicated.unwrap_or(false),
        storage_encoding: backend_response
            .storage_encoding
            .unwrap_or_else(|| "identity".to_owned()),
        stored_size_bytes,
        compressed_size_bytes: prepared.compressed_size_bytes,
        compression_ratio: compression_ratio(
            prepared.raw_size_bytes,
            prepared.compressed_size_bytes,
        ),
    })
}

async fn prepare_artifact_for_upload(
    app: AppHandle,
    upload_id: &str,
    path: &Path,
    file_name: &str,
    artifact_kind: UploadedArtifactKind,
    resolved_hash: Option<ResolvedArtifactHash>,
) -> Result<PreparedArtifactUpload, String> {
    if let Some(resolved_hash) = resolved_hash {
        let file_name_owned = file_name.to_owned();
        let path_for_compress = path.to_path_buf();
        let upload_id_for_compress = upload_id.to_owned();
        let app_for_compress = app.clone();
        let compressed = tauri::async_runtime::spawn_blocking(move || {
            compress_artifact_to_temp(
                &app_for_compress,
                &upload_id_for_compress,
                &path_for_compress,
                &file_name_owned,
                artifact_kind,
                resolved_hash,
            )
        })
        .await
        .map_err(|error| format!("failed to join artifact compression task: {error}"))??;

        return Ok(PreparedArtifactUpload {
            file_name: file_name.to_owned(),
            raw_sha256: compressed.raw_sha256,
            raw_size_bytes: compressed.raw_size_bytes,
            compressed_sha256: compressed.sha256,
            compressed_size_bytes: compressed.size_bytes,
            compressed_file: compressed.temp_file,
        });
    }

    let hashed =
        hash_artifact_for_upload(app.clone(), upload_id, path, file_name, artifact_kind).await?;
    let file_name_owned = file_name.to_owned();
    let path_for_compress = path.to_path_buf();
    let upload_id_for_compress = upload_id.to_owned();
    let app_for_compress = app.clone();
    let compressed = tauri::async_runtime::spawn_blocking(move || {
        compress_artifact_to_temp(
            &app_for_compress,
            &upload_id_for_compress,
            &path_for_compress,
            &file_name_owned,
            artifact_kind,
            ResolvedArtifactHash {
                sha256: hashed.sha256,
                size_bytes: hashed.size_bytes,
            },
        )
    })
    .await
    .map_err(|error| format!("failed to join artifact compression task: {error}"))??;

    Ok(PreparedArtifactUpload {
        file_name: file_name.to_owned(),
        raw_sha256: compressed.raw_sha256,
        raw_size_bytes: compressed.raw_size_bytes,
        compressed_sha256: compressed.sha256,
        compressed_size_bytes: compressed.size_bytes,
        compressed_file: compressed.temp_file,
    })
}

async fn hash_artifact_for_upload(
    app: AppHandle,
    upload_id: &str,
    path: &Path,
    file_name: &str,
    artifact_kind: UploadedArtifactKind,
) -> Result<HashedJarArtifact, String> {
    let file_name_owned = file_name.to_owned();
    let path_for_hash = path.to_path_buf();
    let upload_id_for_hash = upload_id.to_owned();
    let app_for_hash = app.clone();
    let hashed = tauri::async_runtime::spawn_blocking(move || {
        hash_and_validate_jar(
            &app_for_hash,
            &upload_id_for_hash,
            &path_for_hash,
            &file_name_owned,
            artifact_kind,
        )
    })
    .await
    .map_err(|error| format!("failed to join jar hashing task: {error}"))??;
    Ok(hashed)
}

fn hash_and_validate_jar(
    app: &AppHandle,
    upload_id: &str,
    path: &Path,
    file_name: &str,
    artifact_kind: UploadedArtifactKind,
) -> Result<HashedJarArtifact, String> {
    let mut reader = StdBufReader::new(
        StdFile::open(path)
            .map_err(|error| format!("failed to open {file_name} for hashing: {error}"))?,
    );
    let mut hasher = Sha256::new();
    let mut prefix_bytes = [0_u8; 4];
    let mut prefix_len = 0_usize;
    let mut processed = 0_u64;
    let mut last_emitted = 0_u64;
    let mut buffer = vec![0_u8; crate::HASH_CHUNK_SIZE];

    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| format!("failed to read {file_name} while hashing: {error}"))?;
        if read == 0 {
            break;
        }

        let chunk = &buffer[..read];
        hasher.update(chunk);
        processed += read as u64;

        if prefix_len < prefix_bytes.len() {
            let copy_len = (prefix_bytes.len() - prefix_len).min(read);
            prefix_bytes[prefix_len..prefix_len + copy_len].copy_from_slice(&chunk[..copy_len]);
            prefix_len += copy_len;
        }

        if processed == read as u64
            || processed.saturating_sub(last_emitted) >= crate::PROGRESS_EMIT_INTERVAL_BYTES
        {
            last_emitted = processed;
            emit_upload_event(
                app,
                UploadProgressEvent {
                    upload_id: upload_id.to_owned(),
                    stage: "hashing".to_owned(),
                    bytes_processed: processed,
                    total_bytes: 0,
                    message: format!("正在计算 {} 的 SHA-256", file_name),
                    sha256: None,
                    compressed_size_bytes: None,
                    artifact_id: None,
                    deduplicated: None,
                    storage_encoding: None,
                    compression_ratio: None,
                },
            );
        }
    }

    if processed == 0 {
        return Err(format!("{file_name} 为空，无法上传"));
    }

    artifact_kind.validate_magic(&prefix_bytes[..prefix_len], file_name)?;

    let sha256 = hex_encode(hasher.finalize());
    emit_upload_event(
        app,
        UploadProgressEvent {
            upload_id: upload_id.to_owned(),
            stage: "hashing".to_owned(),
            bytes_processed: processed,
            total_bytes: processed,
            message: format!("{} 的 SHA-256 已计算完成", file_name),
            sha256: Some(sha256.clone()),
            compressed_size_bytes: None,
            artifact_id: None,
            deduplicated: None,
            storage_encoding: None,
            compression_ratio: None,
        },
    );

    Ok(HashedJarArtifact {
        sha256,
        size_bytes: processed,
    })
}

fn compress_artifact_to_temp(
    app: &AppHandle,
    upload_id: &str,
    path: &Path,
    file_name: &str,
    artifact_kind: UploadedArtifactKind,
    expected_raw: ResolvedArtifactHash,
) -> Result<CompressedJarArtifact, String> {
    let mut reader = StdBufReader::new(
        StdFile::open(path)
            .map_err(|error| format!("failed to open {file_name} for compression: {error}"))?,
    );
    let temp_file = NamedTempFile::new()
        .map_err(|error| format!("failed to create zstd temp file for {file_name}: {error}"))?;
    let writer =
        HashingWriter::new(BufWriter::new(temp_file.reopen().map_err(|error| {
            format!("failed to reopen zstd temp file for {file_name}: {error}")
        })?));
    let mut encoder = zstd::stream::write::Encoder::new(writer, crate::ZSTD_COMPRESSION_LEVEL)
        .map_err(|error| format!("failed to create zstd encoder for {file_name}: {error}"))?;

    let mut raw_hasher = Sha256::new();
    let mut prefix_bytes = [0_u8; 4];
    let mut prefix_len = 0_usize;
    let mut processed = 0_u64;
    let mut last_emitted = 0_u64;
    let mut buffer = vec![0_u8; crate::HASH_CHUNK_SIZE];

    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| format!("failed to read {file_name} while compressing: {error}"))?;
        if read == 0 {
            break;
        }

        let chunk = &buffer[..read];
        raw_hasher.update(chunk);
        if prefix_len < prefix_bytes.len() {
            let copy_len = (prefix_bytes.len() - prefix_len).min(read);
            prefix_bytes[prefix_len..prefix_len + copy_len].copy_from_slice(&chunk[..copy_len]);
            prefix_len += copy_len;
        }

        encoder
            .write_all(chunk)
            .map_err(|error| format!("failed to zstd-compress {file_name}: {error}"))?;
        processed += read as u64;

        if processed == read as u64
            || processed.saturating_sub(last_emitted) >= crate::PROGRESS_EMIT_INTERVAL_BYTES
        {
            last_emitted = processed;
            emit_upload_event(
                app,
                UploadProgressEvent {
                    upload_id: upload_id.to_owned(),
                    stage: "compressing".to_owned(),
                    bytes_processed: processed,
                    total_bytes: expected_raw.size_bytes,
                    message: format!("正在 zstd 压缩 {}", file_name),
                    sha256: None,
                    compressed_size_bytes: None,
                    artifact_id: None,
                    deduplicated: None,
                    storage_encoding: Some("zstd".to_owned()),
                    compression_ratio: None,
                },
            );
        }
    }

    if processed == 0 {
        return Err(format!("{file_name} 为空，无法上传"));
    }

    artifact_kind.validate_magic(&prefix_bytes[..prefix_len], file_name)?;
    let raw_sha256 = hex_encode(raw_hasher.finalize());
    if processed != expected_raw.size_bytes {
        return Err(format!(
            "{file_name} 在上传前发生变化：期望大小 {}，实际大小 {}",
            expected_raw.size_bytes, processed
        ));
    }
    if raw_sha256 != expected_raw.sha256 {
        return Err(format!(
            "{file_name} 在上传前发生变化：期望 SHA-256 {}，实际 SHA-256 {}",
            expected_raw.sha256, raw_sha256
        ));
    }

    let hashing_writer = encoder
        .finish()
        .map_err(|error| format!("failed to finalize zstd compression for {file_name}: {error}"))?;
    let (mut buffered_writer, compressed_sha256, compressed_size_bytes) =
        hashing_writer.into_parts();
    buffered_writer
        .flush()
        .map_err(|error| format!("failed to flush zstd data for {file_name}: {error}"))?;
    drop(buffered_writer);

    emit_upload_event(
        app,
        UploadProgressEvent {
            upload_id: upload_id.to_owned(),
            stage: "compressing".to_owned(),
            bytes_processed: expected_raw.size_bytes,
            total_bytes: expected_raw.size_bytes,
            message: format!(
                "{} 的 zstd 压缩已完成，大小 {}",
                file_name,
                format_bytes(compressed_size_bytes)
            ),
            sha256: None,
            compressed_size_bytes: Some(compressed_size_bytes),
            artifact_id: None,
            deduplicated: None,
            storage_encoding: Some("zstd".to_owned()),
            compression_ratio: Some(compression_ratio(
                expected_raw.size_bytes,
                compressed_size_bytes,
            )),
        },
    );

    Ok(CompressedJarArtifact {
        temp_file,
        sha256: compressed_sha256,
        size_bytes: compressed_size_bytes,
        raw_sha256,
        raw_size_bytes: expected_raw.size_bytes,
    })
}

fn resolve_selected_artifact_file(
    path: FilePath,
    artifact_kind: UploadedArtifactKind,
) -> Result<SelectedJarFile, String> {
    let path = path
        .into_path()
        .map_err(|_| "selected file is not a local filesystem path".to_owned())?;
    build_selected_artifact_file(&path, artifact_kind)
}

fn build_selected_artifact_file(
    path: &Path,
    artifact_kind: UploadedArtifactKind,
) -> Result<SelectedJarFile, String> {
    let file_name = path
        .file_name()
        .and_then(|value| value.to_str())
        .map(ToOwned::to_owned)
        .ok_or_else(|| "selected file does not have a valid UTF-8 filename".to_owned())?;

    artifact_kind.validate_file_name(&file_name)?;

    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("failed to read metadata for {file_name}: {error}"))?;

    if !metadata.is_file() {
        return Err(format!("{file_name} 不是普通文件"));
    }

    Ok(SelectedJarFile {
        path: path.to_string_lossy().into_owned(),
        file_name,
        size_bytes: metadata.len(),
    })
}
