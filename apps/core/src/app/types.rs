use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GeneratedClassReport {
    pub internal_name: String,
    pub binary_name: String,
    pub byte_len: usize,
    pub methods: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SecureClassDefinitionResult {
    pub class_loader_name: String,
    pub stream_handler_name: String,
    pub url_connection_name: String,
    pub native_check_results: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RuntimeReport {
    pub jvm_path: String,
    pub java_vm_pointer: String,
    pub jni_env_pointer: String,
    pub jni_version: String,
    pub generated_classes: Vec<GeneratedClassReport>,
    pub secure_classes: SecureClassDefinitionResult,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LaunchNativeLibrary {
    pub file_name: String,
    pub virtual_path: PathBuf,
    pub payload_path: PathBuf,
    pub storage_encoding: String,
    pub sha256: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LaunchManifest {
    pub application_id: i64,
    pub application_name: String,
    pub main_class: String,
    #[serde(default)]
    pub working_directory: Option<PathBuf>,
    pub entry_jar_path: PathBuf,
    #[serde(default)]
    pub classpath_jar_paths: Vec<PathBuf>,
    #[serde(default)]
    pub native_library_paths: Vec<PathBuf>,
    #[serde(default)]
    pub native_libraries: Vec<LaunchNativeLibrary>,
    #[serde(default)]
    pub arguments: Vec<String>,
}

impl LaunchManifest {
    pub(crate) fn native_library_count(&self) -> usize {
        if !self.native_libraries.is_empty() {
            self.native_libraries.len()
        } else {
            self.native_library_paths.len()
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LaunchResult {
    pub application_id: i64,
    pub application_name: String,
    pub main_class: String,
    pub entry_jar_path: String,
    pub classpath_count: usize,
    pub native_library_count: usize,
    pub secure_classes: SecureClassDefinitionResult,
}

pub(crate) fn manifest_summary(manifest: &LaunchManifest) -> String {
    format!(
        "application_id={} application_name={} main_class={} cwd={} entry={} classpath_count={} native_count={} argument_count={}",
        manifest.application_id,
        manifest.application_name,
        manifest.main_class,
        manifest
            .working_directory
            .as_deref()
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "<inherit>".to_owned()),
        manifest.entry_jar_path.display(),
        manifest.classpath_jar_paths.len(),
        manifest.native_library_count(),
        manifest.arguments.len()
    )
}
