use std::path::PathBuf;

use tauri::{AppHandle, Emitter, Manager};

use crate::types::{LaunchProgressEvent, UploadProgressEvent};

pub(crate) fn sanitize_file_name(value: &str) -> String {
    let sanitized = value
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_') {
                ch
            } else {
                '_'
            }
        })
        .collect::<String>();

    if sanitized.is_empty() {
        "artifact.bin".to_owned()
    } else {
        sanitized
    }
}

pub(crate) fn format_bytes(bytes: u64) -> String {
    if bytes == 0 {
        return "0 B".to_owned();
    }

    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit_index = 0_usize;

    while value >= 1024.0 && unit_index < UNITS.len() - 1 {
        value /= 1024.0;
        unit_index += 1;
    }

    if unit_index == 0 || value >= 10.0 {
        format!("{value:.0} {}", UNITS[unit_index])
    } else {
        format!("{value:.1} {}", UNITS[unit_index])
    }
}

pub(crate) fn compression_ratio(raw_size_bytes: u64, compressed_size_bytes: u64) -> f64 {
    if raw_size_bytes == 0 {
        return 1.0;
    }

    compressed_size_bytes as f64 / raw_size_bytes as f64
}

pub(crate) fn emit_upload_event(app: &AppHandle, payload: UploadProgressEvent) {
    let _ = app.emit(crate::UPLOAD_PROGRESS_EVENT, payload);
}

pub(crate) fn emit_launch_event(app: &AppHandle, payload: LaunchProgressEvent) {
    let _ = app.emit(crate::LAUNCH_PROGRESS_EVENT, payload);
}

pub(crate) fn resolve_cache_root(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map(|path| path.join(crate::CACHE_ROOT_DIR_NAME))
        .map_err(|error| format!("failed to resolve app data directory: {error}"))
}
