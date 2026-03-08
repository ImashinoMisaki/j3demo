mod http;
mod io;
mod launch;
mod types;
mod upload;
mod util;

use std::time::Duration;

pub(crate) const BACKEND_BASE_URL: &str = "https://api.huzuni.dev";
pub(crate) const UPLOAD_PROGRESS_EVENT: &str = "java-artifact-upload-progress";
pub(crate) const LAUNCH_PROGRESS_EVENT: &str = "java-application-launch-progress";
pub(crate) const HASH_CHUNK_SIZE: usize = 1024 * 1024;
pub(crate) const PROGRESS_EMIT_INTERVAL_BYTES: u64 = 512 * 1024;
pub(crate) const UPLOAD_TIMEOUT: Duration = Duration::from_secs(300);
pub(crate) const LAUNCH_TIMEOUT: Duration = Duration::from_secs(300);
pub(crate) const DOWNLOAD_IDLE_TIMEOUT: Duration = Duration::from_secs(20);
pub(crate) const DOWNLOAD_RETRY_BASE_DELAY_SECS: u64 = 2;
pub(crate) const DOWNLOAD_MAX_ATTEMPTS: usize = 3;
pub(crate) const ZSTD_COMPRESSION_LEVEL: i32 = 9;
pub(crate) const CACHE_ROOT_DIR_NAME: &str = "launch-cache";
pub(crate) const ARTIFACT_CACHE_DIR_NAME: &str = "artifacts";
pub(crate) const APPLICATION_CACHE_DIR_NAME: &str = "applications";
pub(crate) const APPLICATION_NATIVE_RUNTIME_DIR_NAME: &str = "native-runtime";
pub(crate) const LAUNCH_LOG_FILE_NAME: &str = "launch.log";
pub(crate) const LAUNCH_MANIFEST_FILE_NAME: &str = "launch-manifest.json";
pub(crate) const LAUNCHER_SOURCE_MARKERS: &[&str] = &[
    "Cargo.toml",
    "src/main.rs",
    "src/lib.rs",
    "src/app.rs",
    "src/jvm.rs",
    "src/windows_native_libraries.rs",
];

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            upload::register_user,
            upload::login_user,
            upload::pick_entry_jar,
            upload::pick_classpath_jars,
            upload::pick_native_jars,
            upload::resolve_java_artifacts,
            upload::upload_java_artifact,
            launch::launch_java_application
        ])
        .run(tauri::generate_context!())
        .expect("error while running jvmsense3 tauri client");
}
