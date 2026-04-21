mod http;
mod io;
mod launch;
mod types;
mod upload;
mod util;

use std::time::Duration;

use tauri::Manager;
#[cfg(desktop)]
use tauri_plugin_deep_link::DeepLinkExt;

pub(crate) const DEFAULT_BACKEND_BASE_URL: &str = "https://api.huzuni.dev";
pub(crate) const DEEP_LINK_SCHEME: &str = "jvmsense3";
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
    "apps/core/Cargo.toml",
    "apps/core/src/main.rs",
    "apps/core/src/lib.rs",
    "apps/core/src/app.rs",
    "apps/core/src/jvm.rs",
    "apps/core/src/windows_native_libraries/mod.rs",
];

pub(crate) fn normalize_backend_url(backend_url: &str) -> String {
    let trimmed = backend_url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        DEFAULT_BACKEND_BASE_URL.to_owned()
    } else {
        trimmed.to_owned()
    }
}

pub fn run() {
    let mut builder = tauri::Builder::default();

    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|_app, _argv, _cwd| {}));
    }

    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_deep_link::init())
        .setup(|app| {
            #[cfg(any(windows, target_os = "linux"))]
            app.deep_link().register(DEEP_LINK_SCHEME)?;

            #[cfg(desktop)]
            {
                let app_handle = app.handle().clone();
                app.deep_link().on_open_url(move |_event| {
                    if let Some(window) = app_handle.get_webview_window("main") {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                });
            }

            Ok(())
        })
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
