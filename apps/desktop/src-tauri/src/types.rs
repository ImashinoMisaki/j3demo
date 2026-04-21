use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct AuthRequestRegister {
    pub(crate) username: String,
    pub(crate) email: String,
    pub(crate) password: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct AuthRequestLogin {
    pub(crate) identifier: String,
    pub(crate) password: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct AuthUser {
    pub(crate) id: i32,
    pub(crate) username: String,
    pub(crate) email: String,
    pub(crate) created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct BackendAuthResponse {
    pub(crate) token: String,
    pub(crate) token_type: String,
    pub(crate) expires_at: i64,
    pub(crate) user: AuthUser,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct ClientAuthResponse {
    pub(crate) backend_url: String,
    pub(crate) token: String,
    pub(crate) token_type: String,
    pub(crate) expires_at: i64,
    pub(crate) user: AuthUser,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct SelectedJarFile {
    pub(crate) path: String,
    pub(crate) file_name: String,
    pub(crate) size_bytes: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct BackendJavaArtifactResponse {
    pub(crate) id: i64,
    pub(crate) sha256: String,
    pub(crate) size_bytes: u64,
    pub(crate) content_type: String,
    pub(crate) file_name: String,
    #[serde(default)]
    pub(crate) artifact_kind: Option<String>,
    pub(crate) created_at: i64,
    pub(crate) updated_at: i64,
    #[serde(default)]
    pub(crate) deduplicated: Option<bool>,
    #[serde(default)]
    pub(crate) storage_encoding: Option<String>,
    #[serde(default)]
    pub(crate) stored_size_bytes: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct BackendJavaArtifactResolveResponse {
    pub(crate) file_name: String,
    pub(crate) sha256: String,
    pub(crate) size_bytes: u64,
    pub(crate) artifact_kind: String,
    pub(crate) upload_required: bool,
    pub(crate) deduplicated: bool,
    pub(crate) artifact: Option<BackendJavaArtifactResponse>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct BackendJavaApplicationArtifactRef {
    pub(crate) artifact_id: i64,
    pub(crate) file_name: String,
    pub(crate) sha256: String,
    pub(crate) size_bytes: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct BackendJavaApplicationDetailResponse {
    pub(crate) id: i64,
    pub(crate) name: String,
    pub(crate) main_class: String,
    pub(crate) updated_at: i64,
    pub(crate) entry_artifact: BackendJavaApplicationArtifactRef,
    #[serde(default)]
    pub(crate) classpath: Vec<BackendJavaApplicationArtifactRef>,
    #[serde(default)]
    pub(crate) native: Vec<BackendJavaApplicationArtifactRef>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ClientJavaArtifactUploadResponse {
    pub(crate) id: i64,
    pub(crate) sha256: String,
    pub(crate) size_bytes: u64,
    pub(crate) content_type: String,
    pub(crate) file_name: String,
    pub(crate) artifact_kind: String,
    pub(crate) created_at: i64,
    pub(crate) updated_at: i64,
    pub(crate) deduplicated: bool,
    pub(crate) storage_encoding: String,
    pub(crate) stored_size_bytes: u64,
    pub(crate) compressed_size_bytes: u64,
    pub(crate) compression_ratio: f64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ClientJavaArtifactResolveInput {
    pub(crate) upload_id: String,
    pub(crate) file_path: String,
    pub(crate) artifact_kind: String,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ClientJavaArtifactResolveResponse {
    pub(crate) upload_id: String,
    pub(crate) file_name: String,
    pub(crate) sha256: String,
    pub(crate) size_bytes: u64,
    pub(crate) artifact_kind: String,
    pub(crate) upload_required: bool,
    pub(crate) artifact_id: Option<i64>,
    pub(crate) deduplicated: bool,
    pub(crate) storage_encoding: Option<String>,
    pub(crate) stored_size_bytes: Option<u64>,
    pub(crate) compression_ratio: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct UploadProgressEvent {
    pub(crate) upload_id: String,
    pub(crate) stage: String,
    pub(crate) bytes_processed: u64,
    pub(crate) total_bytes: u64,
    pub(crate) message: String,
    pub(crate) sha256: Option<String>,
    pub(crate) compressed_size_bytes: Option<u64>,
    pub(crate) artifact_id: Option<i64>,
    pub(crate) deduplicated: Option<bool>,
    pub(crate) storage_encoding: Option<String>,
    pub(crate) compression_ratio: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct LaunchProgressEvent {
    pub(crate) application_id: i64,
    pub(crate) stage: String,
    pub(crate) bytes_processed: u64,
    pub(crate) total_bytes: u64,
    pub(crate) message: String,
    pub(crate) artifact_id: Option<i64>,
    pub(crate) artifact_file_name: Option<String>,
    pub(crate) cache_path: Option<String>,
    pub(crate) log_path: Option<String>,
    pub(crate) launcher_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct ClientJavaApplicationLaunchResponse {
    pub(crate) application_id: i64,
    pub(crate) application_name: String,
    pub(crate) main_class: String,
    pub(crate) launcher_path: String,
    pub(crate) cache_root: String,
    pub(crate) manifest_path: String,
    pub(crate) log_path: String,
    pub(crate) pid: u32,
}

pub(crate) struct PreparedArtifactUpload {
    pub(crate) file_name: String,
    pub(crate) raw_sha256: String,
    pub(crate) raw_size_bytes: u64,
    pub(crate) compressed_sha256: String,
    pub(crate) compressed_size_bytes: u64,
    pub(crate) compressed_file: NamedTempFile,
}

#[derive(Debug, Clone)]
pub(crate) struct ResolvedArtifactHash {
    pub(crate) sha256: String,
    pub(crate) size_bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct JavaArtifactResolveRequestPayload {
    pub(crate) artifacts: Vec<JavaArtifactResolveRequestItem>,
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct JavaArtifactResolveRequestItem {
    pub(crate) file_name: String,
    pub(crate) sha256: String,
    pub(crate) size_bytes: u64,
    pub(crate) artifact_kind: String,
}

#[derive(Debug, Clone)]
pub(crate) struct ResolvedArtifactCandidate {
    pub(crate) upload_id: String,
    pub(crate) file_name: String,
    pub(crate) artifact_kind: UploadedArtifactKind,
    pub(crate) raw_sha256: String,
    pub(crate) raw_size_bytes: u64,
}

pub(crate) struct MaterializedApplication {
    pub(crate) cache_root: PathBuf,
    pub(crate) manifest_path: PathBuf,
    pub(crate) log_path: PathBuf,
    pub(crate) working_directory: PathBuf,
    pub(crate) entry_jar_path: PathBuf,
    pub(crate) classpath_jar_paths: Vec<PathBuf>,
    pub(crate) native_libraries: Vec<jvmsense3::LaunchNativeLibrary>,
}

pub(crate) struct DownloadedArtifactPayload {
    pub(crate) compressed_file: NamedTempFile,
    pub(crate) storage_encoding: String,
    pub(crate) downloaded_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct NativeLibraryCacheMetadata {
    pub(crate) file_name: String,
    pub(crate) sha256: String,
    pub(crate) size_bytes: u64,
    pub(crate) storage_encoding: String,
    pub(crate) payload_size_bytes: u64,
}

pub(crate) enum DownloadArtifactError {
    Retriable(String),
    Fatal(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UploadedArtifactKind {
    JavaArchive,
    NativeLibrary,
}

impl UploadedArtifactKind {
    pub(crate) fn from_input(value: &str) -> Result<Self, String> {
        match value.trim().to_ascii_lowercase().as_str() {
            "java-archive" | "entry" | "classpath" => Ok(Self::JavaArchive),
            "native-library" | "native" => Ok(Self::NativeLibrary),
            other => Err(format!("unsupported artifact kind: {other}")),
        }
    }

    pub(crate) fn request_header_value(self) -> &'static str {
        match self {
            Self::JavaArchive => "java-archive",
            Self::NativeLibrary => "native-library",
        }
    }

    pub(crate) fn content_type_header(self) -> &'static str {
        match self {
            Self::JavaArchive => "application/java-archive",
            Self::NativeLibrary => "application/octet-stream",
        }
    }

    pub(crate) fn picker_label(self) -> &'static str {
        match self {
            Self::JavaArchive => "Java archive",
            Self::NativeLibrary => "Native library",
        }
    }

    pub(crate) fn picker_extensions(self) -> &'static [&'static str] {
        match self {
            Self::JavaArchive => &["jar"],
            Self::NativeLibrary => &["dll", "so", "dylib"],
        }
    }

    pub(crate) fn cache_directory_name(self) -> &'static str {
        match self {
            Self::JavaArchive => "java-archives",
            Self::NativeLibrary => "native-libraries",
        }
    }

    pub(crate) fn launch_group_label(self) -> &'static str {
        match self {
            Self::JavaArchive => "jar",
            Self::NativeLibrary => "native",
        }
    }

    pub(crate) fn validate_file_name(self, file_name: &str) -> Result<(), String> {
        let normalized = file_name.to_ascii_lowercase();
        match self {
            Self::JavaArchive => {
                if normalized.ends_with(".jar") {
                    Ok(())
                } else {
                    Err(format!("{file_name} 不是 .jar 文件"))
                }
            }
            Self::NativeLibrary => {
                if normalized.ends_with(".dll")
                    || normalized.ends_with(".so")
                    || normalized.ends_with(".dylib")
                {
                    Ok(())
                } else {
                    Err(format!("{file_name} 不是受支持的 native 库文件"))
                }
            }
        }
    }

    pub(crate) fn validate_magic(self, prefix_bytes: &[u8], file_name: &str) -> Result<(), String> {
        match self {
            Self::JavaArchive => {
                if looks_like_jar_archive(prefix_bytes) {
                    Ok(())
                } else {
                    Err(format!("{file_name} 不是有效的 JAR/ZIP 文件"))
                }
            }
            Self::NativeLibrary => {
                if looks_like_native_library(file_name, prefix_bytes) {
                    Ok(())
                } else {
                    Err(format!("{file_name} 不是有效的 native 库文件"))
                }
            }
        }
    }
}

pub(crate) struct HashedJarArtifact {
    pub(crate) sha256: String,
    pub(crate) size_bytes: u64,
}

pub(crate) struct CompressedJarArtifact {
    pub(crate) temp_file: NamedTempFile,
    pub(crate) sha256: String,
    pub(crate) size_bytes: u64,
    pub(crate) raw_sha256: String,
    pub(crate) raw_size_bytes: u64,
}

fn looks_like_jar_archive(prefix_bytes: &[u8]) -> bool {
    if prefix_bytes.len() < 4 {
        return false;
    }

    prefix_bytes[0] == 0x50
        && prefix_bytes[1] == 0x4b
        && ((prefix_bytes[2] == 0x03 && prefix_bytes[3] == 0x04)
            || (prefix_bytes[2] == 0x05 && prefix_bytes[3] == 0x06)
            || (prefix_bytes[2] == 0x07 && prefix_bytes[3] == 0x08))
}

fn looks_like_native_library(file_name: &str, prefix_bytes: &[u8]) -> bool {
    let lower_name = file_name.to_ascii_lowercase();
    if lower_name.ends_with(".dll") {
        return prefix_bytes.len() >= 2 && prefix_bytes[0] == 0x4d && prefix_bytes[1] == 0x5a;
    }

    if lower_name.ends_with(".so") {
        return prefix_bytes.len() >= 4
            && prefix_bytes[0] == 0x7f
            && prefix_bytes[1] == 0x45
            && prefix_bytes[2] == 0x4c
            && prefix_bytes[3] == 0x46;
    }

    if lower_name.ends_with(".dylib") {
        if prefix_bytes.len() < 4 {
            return false;
        }
        return matches!(
            prefix_bytes,
            [0xfe, 0xed, 0xfa, 0xce, ..]
                | [0xfe, 0xed, 0xfa, 0xcf, ..]
                | [0xce, 0xfa, 0xed, 0xfe, ..]
                | [0xcf, 0xfa, 0xed, 0xfe, ..]
                | [0xca, 0xfe, 0xba, 0xbe, ..]
                | [0xbe, 0xba, 0xfe, 0xca, ..]
                | [0xca, 0xfe, 0xba, 0xbf, ..]
                | [0xbf, 0xba, 0xfe, 0xca, ..]
        );
    }

    false
}
