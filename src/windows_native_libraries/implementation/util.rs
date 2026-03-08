use super::*;

pub(super) unsafe fn wide_ptr_to_string(value: *const u16) -> Result<String> {
    if value.is_null() {
        bail!("wide module name pointer is null");
    }

    let mut len = 0usize;
    while unsafe { *value.add(len) } != 0 {
        len += 1;
    }
    let slice = unsafe { std::slice::from_raw_parts(value, len) };
    Ok(std::ffi::OsString::from_wide(slice)
        .to_string_lossy()
        .into_owned())
}

pub(super) unsafe fn ansi_ptr_to_string(value: *const u8) -> Result<String> {
    if value.is_null() {
        bail!("ansi module name pointer is null");
    }

    Ok(unsafe { CStr::from_ptr(value.cast()) }
        .to_string_lossy()
        .into_owned())
}

pub(super) fn ansi_ptr_to_string_lossy(value: *const u8) -> String {
    if value.is_null() {
        return "<null>".to_owned();
    }

    unsafe { CStr::from_ptr(value.cast()) }
        .to_string_lossy()
        .into_owned()
}

pub(super) fn normalize_windows_path(path: &Path) -> String {
    normalize_request_string(&path.display().to_string())
}

pub(super) fn normalize_request_string(value: &str) -> String {
    value.replace('/', "\\").to_ascii_lowercase()
}

pub(super) fn normalize_file_name(value: &str) -> String {
    Path::new(value)
        .file_name()
        .and_then(|file_name| file_name.to_str())
        .map(|file_name| file_name.to_ascii_lowercase())
        .unwrap_or_else(|| value.to_ascii_lowercase())
}

pub(super) fn extract_file_name(value: &str) -> Option<String> {
    Path::new(value)
        .file_name()
        .and_then(|file_name| file_name.to_str())
        .map(ToOwned::to_owned)
}

pub(super) fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut result = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut result, "{byte:02x}");
    }
    result
}

pub(super) fn farproc_from_memory_module(value: RawFarproc) -> FARPROC {
    unsafe { std::mem::transmute(value) }
}

pub(super) fn raw_farproc_from_windows(value: FARPROC) -> RawFarproc {
    unsafe { std::mem::transmute(value) }
}

pub(super) fn farproc_from_ptr(value: *mut std_c_void) -> FARPROC {
    unsafe { std::mem::transmute(value) }
}

pub(super) fn is_ordinal_ptr(value: *const u8) -> bool {
    ((value as usize) >> 16) == 0
}

pub(super) extern "C" fn default_alloc(
    address: *mut winapi_c_void,
    size: usize,
    allocation_type: u32,
    protect: u32,
    user_data: *mut std_c_void,
) -> *mut winapi_c_void {
    unsafe { MemoryDefaultAlloc(address, size, allocation_type, protect, user_data) }
}

pub(super) extern "C" fn default_free(
    address: *mut winapi_c_void,
    size: usize,
    free_type: u32,
    user_data: *mut std_c_void,
) -> i32 {
    unsafe { MemoryDefaultFree(address, size, free_type, user_data) }
}
