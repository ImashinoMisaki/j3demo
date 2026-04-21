use std::{
    collections::HashSet,
    env::{join_paths, split_paths},
    fs::File as StdFile,
    io::{self, BufReader as StdBufReader, BufWriter, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::SystemTime,
};

use reqwest::header::{HeaderValue, ACCEPT_ENCODING};
use tauri::AppHandle;
use tempfile::NamedTempFile;
use tokio::{
    fs,
    io::AsyncWriteExt,
    time::{sleep, timeout},
};

use crate::http::{
    build_http_client, extract_backend_error_message, fetch_java_application_detail,
    format_reqwest_transport_error,
};
use crate::io::HashingWriter;
use crate::types::{
    BackendJavaApplicationArtifactRef, BackendJavaApplicationDetailResponse,
    ClientJavaApplicationLaunchResponse, DownloadArtifactError, DownloadedArtifactPayload,
    LaunchProgressEvent, MaterializedApplication, NativeLibraryCacheMetadata, UploadedArtifactKind,
};
use crate::util::{emit_launch_event, resolve_cache_root, sanitize_file_name};

#[tauri::command]
pub(crate) async fn launch_java_application(
    app: AppHandle,
    backend_url: String,
    token: String,
    token_type: String,
    application_id: i64,
) -> Result<ClientJavaApplicationLaunchResponse, String> {
    match launch_java_application_inner(
        app.clone(),
        &backend_url,
        &token,
        &token_type,
        application_id,
    )
    .await
    {
        Ok(response) => {
            emit_launch_event(
                &app,
                LaunchProgressEvent {
                    application_id,
                    stage: "completed".to_owned(),
                    bytes_processed: 0,
                    total_bytes: 0,
                    message: format!("应用已交给 jvmsense3.exe，PID {}", response.pid),
                    artifact_id: None,
                    artifact_file_name: None,
                    cache_path: Some(response.cache_root.clone()),
                    log_path: Some(response.log_path.clone()),
                    launcher_path: Some(response.launcher_path.clone()),
                },
            );
            Ok(response)
        }
        Err(error) => {
            emit_launch_event(
                &app,
                LaunchProgressEvent {
                    application_id,
                    stage: "error".to_owned(),
                    bytes_processed: 0,
                    total_bytes: 0,
                    message: error.clone(),
                    artifact_id: None,
                    artifact_file_name: None,
                    cache_path: None,
                    log_path: None,
                    launcher_path: None,
                },
            );
            Err(error)
        }
    }
}

async fn launch_java_application_inner(
    app: AppHandle,
    backend_url: &str,
    token: &str,
    token_type: &str,
    application_id: i64,
) -> Result<ClientJavaApplicationLaunchResponse, String> {
    emit_launch_event(
        &app,
        LaunchProgressEvent {
            application_id,
            stage: "resolving".to_owned(),
            bytes_processed: 0,
            total_bytes: 0,
            message: "正在加载应用详情...".to_owned(),
            artifact_id: None,
            artifact_file_name: None,
            cache_path: None,
            log_path: None,
            launcher_path: None,
        },
    );

    let application =
        fetch_java_application_detail(backend_url, token, token_type, application_id).await?;
    let materialized =
        materialize_java_application(&app, backend_url, token, token_type, &application).await?;
    emit_launch_event(
        &app,
        LaunchProgressEvent {
            application_id,
            stage: "preparing-launcher".to_owned(),
            bytes_processed: 0,
            total_bytes: 0,
            message: "正在检查本地 jvmsense3.exe...".to_owned(),
            artifact_id: None,
            artifact_file_name: None,
            cache_path: Some(materialized.cache_root.display().to_string()),
            log_path: Some(materialized.log_path.display().to_string()),
            launcher_path: None,
        },
    );

    let launcher_path = resolve_jvmsense3_launcher_path().await?;
    let launch_manifest = jvmsense3::LaunchManifest {
        application_id: application.id,
        application_name: application.name.clone(),
        main_class: application.main_class.clone(),
        working_directory: Some(materialized.working_directory.clone()),
        entry_jar_path: materialized.entry_jar_path.clone(),
        classpath_jar_paths: materialized.classpath_jar_paths.clone(),
        native_library_paths: Vec::new(),
        native_libraries: materialized.native_libraries.clone(),
        arguments: Vec::new(),
    };

    write_launch_manifest(&materialized.manifest_path, &launch_manifest).await?;

    emit_launch_event(
        &app,
        LaunchProgressEvent {
            application_id,
            stage: "launching".to_owned(),
            bytes_processed: 0,
            total_bytes: 0,
            message: format!("正在启动 jvmsense3.exe 运行 {}...", application.name),
            artifact_id: None,
            artifact_file_name: None,
            cache_path: Some(materialized.cache_root.display().to_string()),
            log_path: Some(materialized.log_path.display().to_string()),
            launcher_path: Some(launcher_path.display().to_string()),
        },
    );

    let pid = spawn_jvmsense3_launcher(&launcher_path, &materialized)?;

    Ok(ClientJavaApplicationLaunchResponse {
        application_id: application.id,
        application_name: application.name,
        main_class: application.main_class,
        launcher_path: launcher_path.display().to_string(),
        cache_root: materialized.cache_root.display().to_string(),
        manifest_path: materialized.manifest_path.display().to_string(),
        log_path: materialized.log_path.display().to_string(),
        pid,
    })
}

async fn materialize_java_application(
    app: &AppHandle,
    backend_url: &str,
    token: &str,
    token_type: &str,
    application: &BackendJavaApplicationDetailResponse,
) -> Result<MaterializedApplication, String> {
    let cache_root = resolve_cache_root(app)?;
    let artifacts_root = cache_root.join(crate::ARTIFACT_CACHE_DIR_NAME);
    let application_root = cache_root
        .join(crate::APPLICATION_CACHE_DIR_NAME)
        .join(application.id.to_string())
        .join(application.updated_at.to_string());
    let working_directory = application_root.join("run");

    fs::create_dir_all(&artifacts_root)
        .await
        .map_err(|error| format!("failed to create artifact cache root: {error}"))?;
    fs::create_dir_all(&working_directory)
        .await
        .map_err(|error| format!("failed to create application cache directory: {error}"))?;

    let total_artifacts = 1 + application.classpath.len() + application.native.len();
    let mut artifact_index = 0_usize;

    artifact_index += 1;
    let entry_jar_path = materialize_cached_artifact(
        app,
        backend_url,
        token,
        token_type,
        application.id,
        &application.entry_artifact,
        UploadedArtifactKind::JavaArchive,
        artifact_index,
        total_artifacts,
        &artifacts_root,
    )
    .await?;

    let mut classpath_jar_paths = Vec::with_capacity(application.classpath.len());
    for artifact in &application.classpath {
        artifact_index += 1;
        classpath_jar_paths.push(
            materialize_cached_artifact(
                app,
                backend_url,
                token,
                token_type,
                application.id,
                artifact,
                UploadedArtifactKind::JavaArchive,
                artifact_index,
                total_artifacts,
                &artifacts_root,
            )
            .await?,
        );
    }

    validate_native_library_file_names(&application.native)?;
    let mut native_libraries = Vec::with_capacity(application.native.len());
    for artifact in &application.native {
        artifact_index += 1;
        native_libraries.push(
            materialize_cached_native_library(
                app,
                backend_url,
                token,
                token_type,
                application.id,
                artifact,
                artifact_index,
                total_artifacts,
                &application_root,
                &artifacts_root,
            )
            .await?,
        );
    }

    Ok(MaterializedApplication {
        cache_root,
        manifest_path: application_root.join(crate::LAUNCH_MANIFEST_FILE_NAME),
        log_path: application_root.join(crate::LAUNCH_LOG_FILE_NAME),
        working_directory,
        entry_jar_path,
        classpath_jar_paths,
        native_libraries,
    })
}

async fn materialize_cached_artifact(
    app: &AppHandle,
    backend_url: &str,
    token: &str,
    token_type: &str,
    application_id: i64,
    artifact: &BackendJavaApplicationArtifactRef,
    artifact_kind: UploadedArtifactKind,
    artifact_index: usize,
    total_artifacts: usize,
    artifacts_root: &Path,
) -> Result<PathBuf, String> {
    let file_name = sanitize_file_name(&artifact.file_name);
    let artifact_cache_dir = artifacts_root
        .join(artifact_kind.cache_directory_name())
        .join(&artifact.sha256);
    let cached_path = artifact_cache_dir.join(&file_name);

    fs::create_dir_all(&artifact_cache_dir)
        .await
        .map_err(|error| {
            format!(
                "failed to create local cache directory for {}: {error}",
                artifact.file_name
            )
        })?;

    if let Ok(metadata) = fs::metadata(&cached_path).await {
        if metadata.is_file() && metadata.len() == artifact.size_bytes {
            emit_launch_event(
                app,
                LaunchProgressEvent {
                    application_id,
                    stage: "cached".to_owned(),
                    bytes_processed: artifact.size_bytes,
                    total_bytes: artifact.size_bytes,
                    message: format!(
                        "已复用缓存中的 {} {}/{}: {}",
                        artifact_kind.launch_group_label(),
                        artifact_index,
                        total_artifacts,
                        artifact.file_name
                    ),
                    artifact_id: Some(artifact.artifact_id),
                    artifact_file_name: Some(artifact.file_name.clone()),
                    cache_path: Some(cached_path.display().to_string()),
                    log_path: None,
                    launcher_path: None,
                },
            );
            return Ok(cached_path);
        }

        let _ = fs::remove_file(&cached_path).await;
    }

    emit_launch_event(
        app,
        LaunchProgressEvent {
            application_id,
            stage: "downloading".to_owned(),
            bytes_processed: 0,
            total_bytes: 0,
            message: format!(
                "正在下载 {} {}/{}: {}",
                artifact_kind.launch_group_label(),
                artifact_index,
                total_artifacts,
                artifact.file_name
            ),
            artifact_id: Some(artifact.artifact_id),
            artifact_file_name: Some(artifact.file_name.clone()),
            cache_path: Some(cached_path.display().to_string()),
            log_path: None,
            launcher_path: None,
        },
    );

    let downloaded = download_artifact_with_retry(
        app,
        backend_url,
        token,
        token_type,
        application_id,
        artifact,
        &artifact_kind,
        &artifact_cache_dir,
        &cached_path,
    )
    .await?;

    emit_launch_event(
        app,
        LaunchProgressEvent {
            application_id,
            stage: "extracting".to_owned(),
            bytes_processed: downloaded.downloaded_bytes,
            total_bytes: downloaded.downloaded_bytes,
            message: format!("正在解压并校验 {}", artifact.file_name),
            artifact_id: Some(artifact.artifact_id),
            artifact_file_name: Some(artifact.file_name.clone()),
            cache_path: Some(cached_path.display().to_string()),
            log_path: None,
            launcher_path: None,
        },
    );

    let compressed_path = downloaded.compressed_file.path().to_path_buf();
    let cached_path_for_write = cached_path.clone();
    let expected_sha256 = artifact.sha256.clone();
    let expected_size = artifact.size_bytes;
    let file_name_for_write = artifact.file_name.clone();
    let storage_encoding = downloaded.storage_encoding;
    tauri::async_runtime::spawn_blocking(move || {
        materialize_downloaded_artifact(
            &compressed_path,
            &cached_path_for_write,
            &expected_sha256,
            expected_size,
            &storage_encoding,
            &file_name_for_write,
        )
    })
    .await
    .map_err(|error| format!("failed to join artifact extraction task: {error}"))??;

    emit_launch_event(
        app,
        LaunchProgressEvent {
            application_id,
            stage: "cached".to_owned(),
            bytes_processed: artifact.size_bytes,
            total_bytes: artifact.size_bytes,
            message: format!("{} 已缓存到本地", artifact.file_name),
            artifact_id: Some(artifact.artifact_id),
            artifact_file_name: Some(artifact.file_name.clone()),
            cache_path: Some(cached_path.display().to_string()),
            log_path: None,
            launcher_path: None,
        },
    );

    Ok(cached_path)
}

fn validate_native_library_file_names(
    native_artifacts: &[BackendJavaApplicationArtifactRef],
) -> Result<(), String> {
    let mut seen = HashSet::with_capacity(native_artifacts.len());

    for artifact in native_artifacts {
        let normalized = sanitize_file_name(&artifact.file_name).to_ascii_lowercase();
        if !seen.insert(normalized) {
            return Err(format!(
                "duplicate native library filename in application payload: {}",
                artifact.file_name
            ));
        }
    }

    Ok(())
}

async fn materialize_cached_native_library(
    app: &AppHandle,
    backend_url: &str,
    token: &str,
    token_type: &str,
    application_id: i64,
    artifact: &BackendJavaApplicationArtifactRef,
    artifact_index: usize,
    total_artifacts: usize,
    application_root: &Path,
    artifacts_root: &Path,
) -> Result<jvmsense3::LaunchNativeLibrary, String> {
    let file_name = sanitize_file_name(&artifact.file_name);
    let artifact_cache_dir = artifacts_root
        .join(UploadedArtifactKind::NativeLibrary.cache_directory_name())
        .join(&artifact.sha256);
    let payload_path = artifact_cache_dir.join(format!("{file_name}.payload"));
    let metadata_path = artifact_cache_dir.join(format!("{file_name}.payload.json"));
    let virtual_runtime_dir = application_root.join(crate::APPLICATION_NATIVE_RUNTIME_DIR_NAME);
    let virtual_path = virtual_runtime_dir.join(&file_name);

    fs::create_dir_all(&artifact_cache_dir)
        .await
        .map_err(|error| {
            format!(
                "failed to create local cache directory for {}: {error}",
                artifact.file_name
            )
        })?;
    fs::create_dir_all(&virtual_runtime_dir)
        .await
        .map_err(|error| format!("failed to create native runtime directory: {error}"))?;

    if let Some(metadata) =
        try_read_native_library_cache_metadata(&metadata_path, &payload_path, artifact).await?
    {
        emit_launch_event(
            app,
            LaunchProgressEvent {
                application_id,
                stage: "cached".to_owned(),
                bytes_processed: artifact.size_bytes,
                total_bytes: artifact.size_bytes,
                message: format!(
                    "已复用缓存中的 native {}/{}: {}",
                    artifact_index, total_artifacts, artifact.file_name
                ),
                artifact_id: Some(artifact.artifact_id),
                artifact_file_name: Some(artifact.file_name.clone()),
                cache_path: Some(payload_path.display().to_string()),
                log_path: None,
                launcher_path: None,
            },
        );

        return Ok(jvmsense3::LaunchNativeLibrary {
            file_name: artifact.file_name.clone(),
            virtual_path,
            payload_path,
            storage_encoding: metadata.storage_encoding,
            sha256: artifact.sha256.clone(),
            size_bytes: artifact.size_bytes,
        });
    }

    emit_launch_event(
        app,
        LaunchProgressEvent {
            application_id,
            stage: "downloading".to_owned(),
            bytes_processed: 0,
            total_bytes: 0,
            message: format!(
                "正在下载 native {}/{}: {}",
                artifact_index, total_artifacts, artifact.file_name
            ),
            artifact_id: Some(artifact.artifact_id),
            artifact_file_name: Some(artifact.file_name.clone()),
            cache_path: Some(payload_path.display().to_string()),
            log_path: None,
            launcher_path: None,
        },
    );

    let downloaded = download_artifact_with_retry(
        app,
        backend_url,
        token,
        token_type,
        application_id,
        artifact,
        &UploadedArtifactKind::NativeLibrary,
        &artifact_cache_dir,
        &payload_path,
    )
    .await?;

    persist_native_library_payload(
        downloaded.compressed_file,
        &payload_path,
        &metadata_path,
        NativeLibraryCacheMetadata {
            file_name: artifact.file_name.clone(),
            sha256: artifact.sha256.clone(),
            size_bytes: artifact.size_bytes,
            storage_encoding: downloaded.storage_encoding.clone(),
            payload_size_bytes: downloaded.downloaded_bytes,
        },
        &artifact.file_name,
    )
    .await?;

    emit_launch_event(
        app,
        LaunchProgressEvent {
            application_id,
            stage: "cached".to_owned(),
            bytes_processed: artifact.size_bytes,
            total_bytes: artifact.size_bytes,
            message: format!("{} 已缓存为内存 native payload", artifact.file_name),
            artifact_id: Some(artifact.artifact_id),
            artifact_file_name: Some(artifact.file_name.clone()),
            cache_path: Some(payload_path.display().to_string()),
            log_path: None,
            launcher_path: None,
        },
    );

    Ok(jvmsense3::LaunchNativeLibrary {
        file_name: artifact.file_name.clone(),
        virtual_path,
        payload_path,
        storage_encoding: downloaded.storage_encoding,
        sha256: artifact.sha256.clone(),
        size_bytes: artifact.size_bytes,
    })
}

async fn try_read_native_library_cache_metadata(
    metadata_path: &Path,
    payload_path: &Path,
    artifact: &BackendJavaApplicationArtifactRef,
) -> Result<Option<NativeLibraryCacheMetadata>, String> {
    let metadata_bytes = match fs::read(metadata_path).await {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!(
                "failed to read native cache metadata for {}: {error}",
                artifact.file_name
            ))
        }
    };

    let metadata =
        serde_json::from_slice::<NativeLibraryCacheMetadata>(&metadata_bytes).map_err(|error| {
            format!(
                "failed to decode native cache metadata for {}: {error}",
                artifact.file_name
            )
        })?;
    if metadata.file_name != artifact.file_name
        || metadata.sha256 != artifact.sha256
        || metadata.size_bytes != artifact.size_bytes
    {
        return Ok(None);
    }

    let payload_metadata = match fs::metadata(payload_path).await {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(format!(
                "failed to read cached native payload for {}: {error}",
                artifact.file_name
            ))
        }
    };
    if !payload_metadata.is_file() || payload_metadata.len() != metadata.payload_size_bytes {
        return Ok(None);
    }

    Ok(Some(metadata))
}

async fn persist_native_library_payload(
    payload_file: NamedTempFile,
    payload_path: &Path,
    metadata_path: &Path,
    metadata: NativeLibraryCacheMetadata,
    file_name: &str,
) -> Result<(), String> {
    if fs::try_exists(payload_path).await.map_err(|error| {
        format!("failed to inspect cached native payload for {file_name}: {error}")
    })? {
        let _ = fs::remove_file(payload_path).await;
    }

    payload_file.persist(payload_path).map_err(|error| {
        format!("failed to persist cached native payload for {file_name}: {error}")
    })?;

    let metadata_bytes = serde_json::to_vec_pretty(&metadata).map_err(|error| {
        format!("failed to serialize native cache metadata for {file_name}: {error}")
    })?;
    fs::write(metadata_path, metadata_bytes)
        .await
        .map_err(|error| format!("failed to write native cache metadata for {file_name}: {error}"))
}

fn materialize_downloaded_artifact(
    compressed_path: &Path,
    final_path: &Path,
    expected_sha256: &str,
    expected_size: u64,
    storage_encoding: &str,
    file_name: &str,
) -> Result<(), String> {
    let parent = final_path
        .parent()
        .ok_or_else(|| format!("failed to resolve local cache directory for {file_name}"))?;
    let temp_file = NamedTempFile::new_in(parent).map_err(|error| {
        format!("failed to allocate temp extracted file for {file_name}: {error}")
    })?;
    let temp_handle = temp_file.reopen().map_err(|error| {
        format!("failed to reopen temp extracted file for {file_name}: {error}")
    })?;
    let mut hashing_writer = HashingWriter::new(BufWriter::new(temp_handle));

    match storage_encoding {
        "zstd" => {
            let input = StdFile::open(compressed_path).map_err(|error| {
                format!("failed to open compressed cache for {file_name}: {error}")
            })?;
            let mut decoder =
                zstd::stream::read::Decoder::new(StdBufReader::new(input)).map_err(|error| {
                    format!("failed to create zstd decoder for {file_name}: {error}")
                })?;
            io::copy(&mut decoder, &mut hashing_writer)
                .map_err(|error| format!("failed to zstd-decompress {file_name}: {error}"))?;
        }
        "identity" => {
            let mut input = StdBufReader::new(StdFile::open(compressed_path).map_err(|error| {
                format!("failed to open cached payload for {file_name}: {error}")
            })?);
            io::copy(&mut input, &mut hashing_writer).map_err(|error| {
                format!("failed to copy cached payload for {file_name}: {error}")
            })?;
        }
        other => {
            return Err(format!(
                "unsupported artifact storage encoding {other} for {file_name}"
            ));
        }
    }

    let (mut buffered_writer, actual_sha256, actual_size) = hashing_writer.into_parts();
    buffered_writer
        .flush()
        .map_err(|error| format!("failed to flush extracted file for {file_name}: {error}"))?;
    drop(buffered_writer);

    if actual_size != expected_size {
        return Err(format!(
            "extracted size mismatch for {file_name}: expected {expected_size} bytes, got {actual_size} bytes"
        ));
    }
    if actual_sha256 != expected_sha256 {
        return Err(format!(
            "extracted SHA-256 mismatch for {file_name}: expected {expected_sha256}, got {actual_sha256}"
        ));
    }

    if final_path.exists() {
        std::fs::remove_file(final_path)
            .map_err(|error| format!("failed to replace cached file for {file_name}: {error}"))?;
    }

    temp_file
        .persist(final_path)
        .map_err(|error| format!("failed to persist cached file for {file_name}: {error}"))?;

    Ok(())
}

async fn download_artifact_with_retry(
    app: &AppHandle,
    backend_url: &str,
    token: &str,
    token_type: &str,
    application_id: i64,
    artifact: &BackendJavaApplicationArtifactRef,
    artifact_kind: &UploadedArtifactKind,
    artifact_cache_dir: &Path,
    cached_path: &Path,
) -> Result<DownloadedArtifactPayload, String> {
    let mut last_error = String::new();

    for attempt in 1..=crate::DOWNLOAD_MAX_ATTEMPTS {
        if attempt > 1 {
            emit_launch_event(
                app,
                LaunchProgressEvent {
                    application_id,
                    stage: "retrying".to_owned(),
                    bytes_processed: 0,
                    total_bytes: 0,
                    message: format!(
                        "{} 下载失败，正在重试 {}/{}: {}",
                        artifact_kind.launch_group_label(),
                        attempt,
                        crate::DOWNLOAD_MAX_ATTEMPTS,
                        artifact.file_name
                    ),
                    artifact_id: Some(artifact.artifact_id),
                    artifact_file_name: Some(artifact.file_name.clone()),
                    cache_path: Some(cached_path.display().to_string()),
                    log_path: None,
                    launcher_path: None,
                },
            );
        }

        match download_artifact_once(
            app,
            backend_url,
            token,
            token_type,
            application_id,
            artifact,
            artifact_cache_dir,
            cached_path,
        )
        .await
        {
            Ok(downloaded) => return Ok(downloaded),
            Err(DownloadArtifactError::Fatal(error)) => return Err(error),
            Err(DownloadArtifactError::Retriable(error)) => {
                last_error = error;
                if attempt == crate::DOWNLOAD_MAX_ATTEMPTS {
                    break;
                }

                sleep(download_retry_delay(attempt)).await;
            }
        }
    }

    Err(format!(
        "failed to download {} after {} attempts: {}",
        artifact.file_name,
        crate::DOWNLOAD_MAX_ATTEMPTS,
        last_error
    ))
}

async fn download_artifact_once(
    app: &AppHandle,
    backend_url: &str,
    token: &str,
    token_type: &str,
    application_id: i64,
    artifact: &BackendJavaApplicationArtifactRef,
    artifact_cache_dir: &Path,
    cached_path: &Path,
) -> Result<DownloadedArtifactPayload, DownloadArtifactError> {
    let client = build_http_client(crate::LAUNCH_TIMEOUT).map_err(DownloadArtifactError::Fatal)?;
    let backend_url = crate::normalize_backend_url(backend_url);
    let endpoint = format!(
        "{backend_url}/api/developer/java-artifacts/{}/download",
        artifact.artifact_id
    );
    let mut response = client
        .get(&endpoint)
        .header(ACCEPT_ENCODING, HeaderValue::from_static("identity"))
        .header("Authorization", format!("{token_type} {token}"))
        .send()
        .await
        .map_err(|error| {
            DownloadArtifactError::Retriable(format!(
                "{} for {}",
                format_reqwest_transport_error("failed to download artifact", &endpoint, &error),
                artifact.file_name
            ))
        })?;

    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.map_err(|error| {
            DownloadArtifactError::Retriable(format!(
                "failed to read download error response for {}: {error}",
                artifact.file_name
            ))
        })?;
        let message = extract_backend_error_message(&body);
        let status_message = if message.is_empty() {
            format!(
                "artifact download failed with status {status} for {}",
                artifact.file_name
            )
        } else {
            format!(
                "artifact download failed with status {status} for {}: {message}",
                artifact.file_name
            )
        };

        if status.is_server_error() || status.as_u16() == 408 || status.as_u16() == 429 {
            return Err(DownloadArtifactError::Retriable(status_message));
        }
        return Err(DownloadArtifactError::Fatal(status_message));
    }

    let mut storage_encoding = response
        .headers()
        .get("content-encoding")
        .or_else(|| response.headers().get("x-artifact-storage-encoding"))
        .and_then(|value| value.to_str().ok())
        .unwrap_or("identity")
        .to_owned();
    let stored_size = response
        .headers()
        .get("x-artifact-stored-size")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .or_else(|| response.content_length())
        .unwrap_or(0);

    let compressed_file = NamedTempFile::new_in(artifact_cache_dir).map_err(|error| {
        DownloadArtifactError::Fatal(format!(
            "failed to allocate temp download for {}: {error}",
            artifact.file_name
        ))
    })?;
    let mut download_file = tokio::fs::File::create(compressed_file.path())
        .await
        .map_err(|error| {
            DownloadArtifactError::Fatal(format!(
                "failed to create temp download for {}: {error}",
                artifact.file_name
            ))
        })?;
    let mut downloaded_bytes = 0_u64;
    let mut last_emitted = 0_u64;

    loop {
        let next_chunk = timeout(crate::DOWNLOAD_IDLE_TIMEOUT, response.chunk())
            .await
            .map_err(|_| {
                DownloadArtifactError::Retriable(format!(
                    "download idle timeout for {} after {:?}",
                    artifact.file_name,
                    crate::DOWNLOAD_IDLE_TIMEOUT
                ))
            })?
            .map_err(|error| {
                DownloadArtifactError::Retriable(format!(
                    "failed to read download stream for {}: {error}",
                    artifact.file_name
                ))
            })?;

        let Some(chunk) = next_chunk else {
            break;
        };

        download_file.write_all(&chunk).await.map_err(|error| {
            DownloadArtifactError::Retriable(format!(
                "failed to write temp download for {}: {error}",
                artifact.file_name
            ))
        })?;
        downloaded_bytes += chunk.len() as u64;

        if downloaded_bytes == chunk.len() as u64
            || downloaded_bytes.saturating_sub(last_emitted) >= crate::PROGRESS_EMIT_INTERVAL_BYTES
            || (stored_size > 0 && downloaded_bytes == stored_size)
        {
            last_emitted = downloaded_bytes;
            emit_launch_event(
                app,
                LaunchProgressEvent {
                    application_id,
                    stage: "downloading".to_owned(),
                    bytes_processed: downloaded_bytes,
                    total_bytes: stored_size,
                    message: format!("正在下载 {}", artifact.file_name),
                    artifact_id: Some(artifact.artifact_id),
                    artifact_file_name: Some(artifact.file_name.clone()),
                    cache_path: Some(cached_path.display().to_string()),
                    log_path: None,
                    launcher_path: None,
                },
            );
        }
    }

    download_file.flush().await.map_err(|error| {
        DownloadArtifactError::Retriable(format!(
            "failed to flush temp download for {}: {error}",
            artifact.file_name
        ))
    })?;
    drop(download_file);

    if stored_size > 0 && downloaded_bytes != stored_size {
        if storage_encoding != "identity" && downloaded_bytes == artifact.size_bytes {
            storage_encoding = "identity".to_owned();
        } else {
            return Err(DownloadArtifactError::Retriable(format!(
                "downloaded size mismatch for {}: expected {} bytes, got {} bytes",
                artifact.file_name, stored_size, downloaded_bytes
            )));
        }
    }

    Ok(DownloadedArtifactPayload {
        compressed_file,
        storage_encoding,
        downloaded_bytes,
    })
}

fn download_retry_delay(attempt: usize) -> std::time::Duration {
    let shift = attempt.saturating_sub(1).min(3) as u32;
    std::time::Duration::from_secs(crate::DOWNLOAD_RETRY_BASE_DELAY_SECS << shift)
}

async fn write_launch_manifest(
    manifest_path: &Path,
    manifest: &jvmsense3::LaunchManifest,
) -> Result<(), String> {
    if let Some(parent) = manifest_path.parent() {
        fs::create_dir_all(parent)
            .await
            .map_err(|error| format!("failed to create manifest directory: {error}"))?;
    }

    let bytes = serde_json::to_vec_pretty(manifest)
        .map_err(|error| format!("failed to serialize launch manifest: {error}"))?;
    fs::write(manifest_path, bytes)
        .await
        .map_err(|error| format!("failed to write launch manifest: {error}"))
}

fn spawn_jvmsense3_launcher(
    launcher_path: &Path,
    materialized: &MaterializedApplication,
) -> Result<u32, String> {
    let stdout_log = StdFile::create(&materialized.log_path)
        .map_err(|error| format!("failed to create launch log file: {error}"))?;
    let stderr_log = stdout_log
        .try_clone()
        .map_err(|error| format!("failed to clone launch log file handle: {error}"))?;

    let mut command = Command::new(launcher_path);
    command
        .arg("launch")
        .arg("--manifest")
        .arg(&materialized.manifest_path)
        .current_dir(&materialized.working_directory)
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout_log))
        .stderr(Stdio::from(stderr_log));

    configure_child_native_library_env(&mut command, &materialized.native_libraries)?;

    let child = command
        .spawn()
        .map_err(|error| format!("failed to spawn {}: {error}", launcher_path.display()))?;
    Ok(child.id())
}

fn configure_child_native_library_env(
    command: &mut Command,
    native_libraries: &[jvmsense3::LaunchNativeLibrary],
) -> Result<(), String> {
    let virtual_paths = native_libraries
        .iter()
        .map(|library| library.virtual_path.clone())
        .collect::<Vec<_>>();
    let native_dirs = unique_parent_directories(&virtual_paths);
    if native_dirs.is_empty() {
        return Ok(());
    }

    #[cfg(target_os = "windows")]
    {
        command.env("PATH", merge_paths_with_environment("PATH", &native_dirs)?);
    }

    #[cfg(target_os = "linux")]
    {
        command.env(
            "LD_LIBRARY_PATH",
            merge_paths_with_environment("LD_LIBRARY_PATH", &native_dirs)?,
        );
    }

    #[cfg(target_os = "macos")]
    {
        command.env(
            "DYLD_LIBRARY_PATH",
            merge_paths_with_environment("DYLD_LIBRARY_PATH", &native_dirs)?,
        );
    }

    Ok(())
}

fn merge_paths_with_environment(
    variable_name: &str,
    prepend_paths: &[PathBuf],
) -> Result<std::ffi::OsString, String> {
    let mut merged_paths = prepend_paths.to_vec();
    if let Some(current) = std::env::var_os(variable_name) {
        merged_paths.extend(split_paths(&current).map(PathBuf::from));
    }

    join_paths(merged_paths).map_err(|error| format!("failed to update {variable_name}: {error}"))
}

fn unique_parent_directories(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut unique_dirs = Vec::new();

    for path in paths {
        if let Some(parent) = path.parent() {
            let parent = parent.to_path_buf();
            if !unique_dirs.contains(&parent) {
                unique_dirs.push(parent);
            }
        }
    }

    unique_dirs
}

async fn resolve_jvmsense3_launcher_path() -> Result<PathBuf, String> {
    let executable_name = if cfg!(target_os = "windows") {
        "jvmsense3.exe"
    } else {
        "jvmsense3"
    };

    let current_executable = std::env::current_exe()
        .map_err(|error| format!("failed to resolve current executable path: {error}"))?;
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir.join("..").join("..").join("..");
    let mut candidates = vec![current_executable.with_file_name(executable_name)];
    candidates.push(
        workspace_root
            .join("target")
            .join("debug")
            .join(executable_name),
    );
    candidates.push(
        workspace_root
            .join("target")
            .join("release")
            .join(executable_name),
    );

    let needs_rebuild = candidates
        .iter()
        .find(|candidate| candidate.is_file())
        .map(|candidate| launcher_needs_rebuild(candidate, &workspace_root))
        .unwrap_or_else(|| workspace_root.is_dir());

    if needs_rebuild {
        rebuild_jvmsense3_launcher(&workspace_root).await?;
    }

    for candidate in candidates {
        if candidate.is_file() {
            return Ok(candidate);
        }
    }

    Err(format!(
        "failed to locate {executable_name} next to the Tauri app or in target/{{debug,release}}"
    ))
}

fn launcher_needs_rebuild(launcher_path: &Path, workspace_root: &Path) -> bool {
    let Ok(launcher_modified) = launcher_path
        .metadata()
        .and_then(|metadata| metadata.modified())
    else {
        return true;
    };

    for marker in crate::LAUNCHER_SOURCE_MARKERS {
        let marker_path = workspace_root.join(marker);
        let Ok(source_modified) = marker_path
            .metadata()
            .and_then(|metadata| metadata.modified())
        else {
            continue;
        };
        if is_newer(source_modified, launcher_modified) {
            return true;
        }
    }

    false
}

fn is_newer(left: SystemTime, right: SystemTime) -> bool {
    matches!(left.duration_since(right), Ok(delta) if delta > std::time::Duration::ZERO)
}

async fn rebuild_jvmsense3_launcher(workspace_root: &Path) -> Result<(), String> {
    let workspace_root = workspace_root.to_path_buf();
    tauri::async_runtime::spawn_blocking(move || {
        let cargo_executable = if cfg!(target_os = "windows") {
            "cargo.exe"
        } else {
            "cargo"
        };
        let status = Command::new(cargo_executable)
            .arg("build")
            .arg("-p")
            .arg("jvmsense3")
            .current_dir(&workspace_root)
            .status()
            .map_err(|error| {
                format!("failed to start {cargo_executable} build for jvmsense3: {error}")
            })?;

        if !status.success() {
            return Err(format!(
                "{cargo_executable} build -p jvmsense3 exited with status {status}"
            ));
        }

        Ok(())
    })
    .await
    .map_err(|error| format!("failed to join jvmsense3 build task: {error}"))?
}
