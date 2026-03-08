use std::path::Path;

use anyhow::{bail, Context, Result};

#[cfg(windows)]
use std::os::windows::ffi::OsStrExt;

#[cfg(windows)]
use windows_sys::Win32::System::Environment::SetCurrentDirectoryW;

use super::types::LaunchManifest;

pub(super) fn validate_launch_manifest(manifest: &LaunchManifest) -> Result<()> {
    if manifest.application_id <= 0 {
        bail!("launch manifest application_id must be positive");
    }
    if manifest.application_name.trim().is_empty() {
        bail!("launch manifest application_name must not be empty");
    }
    if manifest.main_class.trim().is_empty() {
        bail!("launch manifest main_class must not be empty");
    }
    if let Some(working_directory) = manifest.working_directory.as_deref() {
        ensure_directory_exists(working_directory, "working_directory")?;
    }

    ensure_file_exists(&manifest.entry_jar_path, "entry_jar_path")?;
    for classpath_path in &manifest.classpath_jar_paths {
        ensure_file_exists(classpath_path, "classpath_jar_paths[]")?;
    }
    if !manifest.native_libraries.is_empty() {
        for native_library in &manifest.native_libraries {
            if native_library.file_name.trim().is_empty() {
                bail!("native_libraries[].file_name must not be empty");
            }
            ensure_file_exists(
                &native_library.payload_path,
                "native_libraries[].payload_path",
            )?;
            if native_library.virtual_path.as_os_str().is_empty() {
                bail!("native_libraries[].virtual_path must not be empty");
            }
            if native_library.storage_encoding != "zstd"
                && native_library.storage_encoding != "identity"
            {
                bail!(
                    "native_libraries[].storage_encoding must be zstd or identity, got {}",
                    native_library.storage_encoding
                );
            }
            if native_library.size_bytes == 0 {
                bail!("native_libraries[].size_bytes must be positive");
            }
            if native_library.sha256.len() != 64
                || !native_library
                    .sha256
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit())
            {
                bail!("native_libraries[].sha256 must be a 64-character hexadecimal string");
            }
        }
    } else {
        for native_path in &manifest.native_library_paths {
            ensure_file_exists(native_path, "native_library_paths[]")?;
        }
    }

    Ok(())
}

pub(super) fn set_launch_current_directory(path: &Path) -> Result<()> {
    set_launch_current_directory_impl(path)
}

fn ensure_file_exists(path: &Path, field: &str) -> Result<()> {
    if !path.is_file() {
        bail!(
            "{field} must reference an existing file: {}",
            path.display()
        );
    }
    Ok(())
}

fn ensure_directory_exists(path: &Path, field: &str) -> Result<()> {
    if !path.is_dir() {
        bail!(
            "{field} must reference an existing directory: {}",
            path.display()
        );
    }
    Ok(())
}

#[cfg(windows)]
fn set_launch_current_directory_impl(path: &Path) -> Result<()> {
    let mut wide_path = path.as_os_str().encode_wide().collect::<Vec<_>>();
    wide_path.push(0);
    let changed = unsafe { SetCurrentDirectoryW(wide_path.as_ptr()) };
    if changed == 0 {
        return Err(std::io::Error::last_os_error()).with_context(|| {
            format!(
                "failed to set launch working directory via SetCurrentDirectoryW to {}",
                path.display()
            )
        });
    }
    Ok(())
}

#[cfg(not(windows))]
fn set_launch_current_directory_impl(path: &Path) -> Result<()> {
    std::env::set_current_dir(path).with_context(|| {
        format!(
            "failed to set launch working directory via std::env::set_current_dir to {}",
            path.display()
        )
    })
}
