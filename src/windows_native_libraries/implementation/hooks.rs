use super::*;

fn cast_hook<T>(hook: *mut std_c_void) -> T
where
    T: Copy,
{
    unsafe { std::mem::transmute_copy(&hook) }
}

pub(super) fn install_hooks() -> Result<()> {
    if HOOKS_READY.get().is_some() {
        return Ok(());
    }

    let load_library_ex_w = unsafe {
        MinHook::create_hook_api(
            "kernel32.dll",
            "LoadLibraryExW",
            detour_load_library_ex_w as *mut std_c_void,
        )
    }
    .map_err(|status| anyhow!("failed to hook LoadLibraryExW: {status:?}"))?;
    let load_library_ex_a = unsafe {
        MinHook::create_hook_api(
            "kernel32.dll",
            "LoadLibraryExA",
            detour_load_library_ex_a as *mut std_c_void,
        )
    }
    .map_err(|status| anyhow!("failed to hook LoadLibraryExA: {status:?}"))?;
    let load_library_w = unsafe {
        MinHook::create_hook_api(
            "kernel32.dll",
            "LoadLibraryW",
            detour_load_library_w as *mut std_c_void,
        )
    }
    .map_err(|status| anyhow!("failed to hook LoadLibraryW: {status:?}"))?;
    let load_library_a = unsafe {
        MinHook::create_hook_api(
            "kernel32.dll",
            "LoadLibraryA",
            detour_load_library_a as *mut std_c_void,
        )
    }
    .map_err(|status| anyhow!("failed to hook LoadLibraryA: {status:?}"))?;
    let get_proc_address = unsafe {
        MinHook::create_hook_api(
            "kernel32.dll",
            "GetProcAddress",
            detour_get_proc_address as *mut std_c_void,
        )
    }
    .map_err(|status| anyhow!("failed to hook GetProcAddress: {status:?}"))?;
    let free_library = unsafe {
        MinHook::create_hook_api(
            "kernel32.dll",
            "FreeLibrary",
            detour_free_library as *mut std_c_void,
        )
    }
    .map_err(|status| anyhow!("failed to hook FreeLibrary: {status:?}"))?;

    LOAD_LIBRARY_EX_W_ORIGINAL
        .set(cast_hook::<LoadLibraryExWFn>(load_library_ex_w))
        .map_err(|_| anyhow!("LoadLibraryExW hook already initialized"))?;
    LOAD_LIBRARY_EX_A_ORIGINAL
        .set(cast_hook::<LoadLibraryExAFn>(load_library_ex_a))
        .map_err(|_| anyhow!("LoadLibraryExA hook already initialized"))?;
    LOAD_LIBRARY_W_ORIGINAL
        .set(cast_hook::<LoadLibraryWFn>(load_library_w))
        .map_err(|_| anyhow!("LoadLibraryW hook already initialized"))?;
    LOAD_LIBRARY_A_ORIGINAL
        .set(cast_hook::<LoadLibraryAFn>(load_library_a))
        .map_err(|_| anyhow!("LoadLibraryA hook already initialized"))?;
    GET_PROC_ADDRESS_ORIGINAL
        .set(cast_hook::<GetProcAddressFn>(get_proc_address))
        .map_err(|_| anyhow!("GetProcAddress hook already initialized"))?;
    FREE_LIBRARY_ORIGINAL
        .set(cast_hook::<FreeLibraryFn>(free_library))
        .map_err(|_| anyhow!("FreeLibrary hook already initialized"))?;

    unsafe { MinHook::enable_all_hooks() }
        .map_err(|status| anyhow!("failed to enable native library hooks: {status:?}"))?;
    HOOKS_READY
        .set(())
        .map_err(|_| anyhow!("native library hooks already enabled"))?;
    Ok(())
}

pub(super) fn install_jvm_library_hooks() -> Result<()> {
    if JVM_HOOKS_READY.get().is_some() {
        return Ok(());
    }

    let jvm_load_library = unsafe {
        MinHook::create_hook_api(
            "jvm.dll",
            "JVM_LoadLibrary",
            detour_jvm_load_library as *mut std_c_void,
        )
    }
    .map_err(|status| anyhow!("failed to hook jvm.dll!JVM_LoadLibrary: {status:?}"))?;
    let jvm_find_library_entry = unsafe {
        MinHook::create_hook_api(
            "jvm.dll",
            "JVM_FindLibraryEntry",
            detour_jvm_find_library_entry as *mut std_c_void,
        )
    }
    .map_err(|status| anyhow!("failed to hook jvm.dll!JVM_FindLibraryEntry: {status:?}"))?;

    JVM_LOAD_LIBRARY_ORIGINAL
        .set(cast_hook::<JvmLoadLibraryFn>(jvm_load_library))
        .map_err(|_| anyhow!("JVM_LoadLibrary hook already initialized"))?;
    JVM_FIND_LIBRARY_ENTRY_ORIGINAL
        .set(cast_hook::<JvmFindLibraryEntryFn>(jvm_find_library_entry))
        .map_err(|_| anyhow!("JVM_FindLibraryEntry hook already initialized"))?;

    let java_native_libraries_find_builtin_lib = unsafe {
            MinHook::create_hook_api(
                "java.dll",
                "Java_jdk_internal_loader_NativeLibraries_findBuiltinLib",
                detour_java_native_libraries_find_builtin_lib as *mut std_c_void,
            )
        }
        .map_err(|status| {
            anyhow!(
                "failed to hook java.dll!Java_jdk_internal_loader_NativeLibraries_findBuiltinLib: {status:?}"
            )
        })?;
    let java_native_libraries_load = unsafe {
        MinHook::create_hook_api(
            "java.dll",
            "Java_jdk_internal_loader_NativeLibraries_load",
            detour_java_native_libraries_load as *mut std_c_void,
        )
    }
    .map_err(|status| {
        anyhow!("failed to hook java.dll!Java_jdk_internal_loader_NativeLibraries_load: {status:?}")
    })?;
    let java_native_libraries_unload = unsafe {
        MinHook::create_hook_api(
            "java.dll",
            "Java_jdk_internal_loader_NativeLibraries_unload",
            detour_java_native_libraries_unload as *mut std_c_void,
        )
    }
    .map_err(|status| {
        anyhow!(
            "failed to hook java.dll!Java_jdk_internal_loader_NativeLibraries_unload: {status:?}"
        )
    })?;
    let java_native_library_find_entry0 = unsafe {
        MinHook::create_hook_api(
            "java.dll",
            "Java_jdk_internal_loader_NativeLibrary_findEntry0",
            detour_java_native_library_find_entry0 as *mut std_c_void,
        )
    }
    .map_err(|status| {
        anyhow!(
            "failed to hook java.dll!Java_jdk_internal_loader_NativeLibrary_findEntry0: {status:?}"
        )
    })?;
    let java_winnt_filesystem_get_boolean_attributes0 = unsafe {
            MinHook::create_hook_api(
                "java.dll",
                "Java_java_io_WinNTFileSystem_getBooleanAttributes0",
                detour_java_winnt_filesystem_get_boolean_attributes0 as *mut std_c_void,
            )
        }
        .map_err(|status| {
            anyhow!(
                "failed to hook java.dll!Java_java_io_WinNTFileSystem_getBooleanAttributes0: {status:?}"
            )
        })?;
    let java_winnt_filesystem_get_length0 = unsafe {
        MinHook::create_hook_api(
            "java.dll",
            "Java_java_io_WinNTFileSystem_getLength0",
            detour_java_winnt_filesystem_get_length0 as *mut std_c_void,
        )
    }
    .map_err(|status| {
        anyhow!("failed to hook java.dll!Java_java_io_WinNTFileSystem_getLength0: {status:?}")
    })?;
    let java_file_input_stream_open0 = unsafe {
        MinHook::create_hook_api(
            "java.dll",
            "Java_java_io_FileInputStream_open0",
            detour_java_file_input_stream_open0 as *mut std_c_void,
        )
    }
    .map_err(|status| {
        anyhow!("failed to hook java.dll!Java_java_io_FileInputStream_open0: {status:?}")
    })?;
    let java_file_input_stream_read0 = unsafe {
        MinHook::create_hook_api(
            "java.dll",
            "Java_java_io_FileInputStream_read0",
            detour_java_file_input_stream_read0 as *mut std_c_void,
        )
    }
    .map_err(|status| {
        anyhow!("failed to hook java.dll!Java_java_io_FileInputStream_read0: {status:?}")
    })?;
    let java_file_input_stream_read_bytes = unsafe {
        MinHook::create_hook_api(
            "java.dll",
            "Java_java_io_FileInputStream_readBytes",
            detour_java_file_input_stream_read_bytes as *mut std_c_void,
        )
    }
    .map_err(|status| {
        anyhow!("failed to hook java.dll!Java_java_io_FileInputStream_readBytes: {status:?}")
    })?;
    let java_file_input_stream_length0 = unsafe {
        MinHook::create_hook_api(
            "java.dll",
            "Java_java_io_FileInputStream_length0",
            detour_java_file_input_stream_length0 as *mut std_c_void,
        )
    }
    .map_err(|status| {
        anyhow!("failed to hook java.dll!Java_java_io_FileInputStream_length0: {status:?}")
    })?;
    let java_file_input_stream_position0 = unsafe {
        MinHook::create_hook_api(
            "java.dll",
            "Java_java_io_FileInputStream_position0",
            detour_java_file_input_stream_position0 as *mut std_c_void,
        )
    }
    .map_err(|status| {
        anyhow!("failed to hook java.dll!Java_java_io_FileInputStream_position0: {status:?}")
    })?;
    let java_file_input_stream_skip0 = unsafe {
        MinHook::create_hook_api(
            "java.dll",
            "Java_java_io_FileInputStream_skip0",
            detour_java_file_input_stream_skip0 as *mut std_c_void,
        )
    }
    .map_err(|status| {
        anyhow!("failed to hook java.dll!Java_java_io_FileInputStream_skip0: {status:?}")
    })?;
    let java_file_input_stream_available0 = unsafe {
        MinHook::create_hook_api(
            "java.dll",
            "Java_java_io_FileInputStream_available0",
            detour_java_file_input_stream_available0 as *mut std_c_void,
        )
    }
    .map_err(|status| {
        anyhow!("failed to hook java.dll!Java_java_io_FileInputStream_available0: {status:?}")
    })?;
    let java_file_descriptor_close0 = unsafe {
        MinHook::create_hook_api(
            "java.dll",
            "Java_java_io_FileDescriptor_close0",
            detour_java_file_descriptor_close0 as *mut std_c_void,
        )
    }
    .map_err(|status| {
        anyhow!("failed to hook java.dll!Java_java_io_FileDescriptor_close0: {status:?}")
    })?;

    JAVA_NATIVE_LIBRARIES_FIND_BUILTIN_LIB_ORIGINAL
        .set(cast_hook::<JavaNativeLibrariesFindBuiltinLibFn>(
            java_native_libraries_find_builtin_lib,
        ))
        .map_err(|_| anyhow!("NativeLibraries.findBuiltinLib hook already initialized"))?;
    JAVA_NATIVE_LIBRARIES_LOAD_ORIGINAL
        .set(cast_hook::<JavaNativeLibrariesLoadFn>(java_native_libraries_load))
        .map_err(|_| anyhow!("NativeLibraries.load hook already initialized"))?;
    JAVA_NATIVE_LIBRARIES_UNLOAD_ORIGINAL
        .set(cast_hook::<JavaNativeLibrariesUnloadFn>(java_native_libraries_unload))
        .map_err(|_| anyhow!("NativeLibraries.unload hook already initialized"))?;
    JAVA_NATIVE_LIBRARY_FIND_ENTRY0_ORIGINAL
        .set(cast_hook::<JavaNativeLibraryFindEntry0Fn>(
            java_native_library_find_entry0,
        ))
        .map_err(|_| anyhow!("NativeLibrary.findEntry0 hook already initialized"))?;
    JAVA_WINNT_FILESYSTEM_GET_BOOLEAN_ATTRIBUTES0_ORIGINAL
        .set(cast_hook::<JavaWinNtFileSystemGetBooleanAttributes0Fn>(
            java_winnt_filesystem_get_boolean_attributes0,
        ))
        .map_err(|_| anyhow!("WinNTFileSystem.getBooleanAttributes0 hook already initialized"))?;
    JAVA_WINNT_FILESYSTEM_GET_LENGTH0_ORIGINAL
        .set(cast_hook::<JavaWinNtFileSystemGetLength0Fn>(
            java_winnt_filesystem_get_length0,
        ))
        .map_err(|_| anyhow!("WinNTFileSystem.getLength0 hook already initialized"))?;
    JAVA_FILE_INPUT_STREAM_OPEN0_ORIGINAL
        .set(cast_hook::<JavaFileInputStreamOpen0Fn>(java_file_input_stream_open0))
        .map_err(|_| anyhow!("FileInputStream.open0 hook already initialized"))?;
    JAVA_FILE_INPUT_STREAM_READ0_ORIGINAL
        .set(cast_hook::<JavaFileInputStreamRead0Fn>(java_file_input_stream_read0))
        .map_err(|_| anyhow!("FileInputStream.read0 hook already initialized"))?;
    JAVA_FILE_INPUT_STREAM_READ_BYTES_ORIGINAL
        .set(cast_hook::<JavaFileInputStreamReadBytesFn>(
            java_file_input_stream_read_bytes,
        ))
        .map_err(|_| anyhow!("FileInputStream.readBytes hook already initialized"))?;
    JAVA_FILE_INPUT_STREAM_LENGTH0_ORIGINAL
        .set(cast_hook::<JavaFileInputStreamLength0Fn>(java_file_input_stream_length0))
        .map_err(|_| anyhow!("FileInputStream.length0 hook already initialized"))?;
    JAVA_FILE_INPUT_STREAM_POSITION0_ORIGINAL
        .set(cast_hook::<JavaFileInputStreamPosition0Fn>(
            java_file_input_stream_position0,
        ))
        .map_err(|_| anyhow!("FileInputStream.position0 hook already initialized"))?;
    JAVA_FILE_INPUT_STREAM_SKIP0_ORIGINAL
        .set(cast_hook::<JavaFileInputStreamSkip0Fn>(java_file_input_stream_skip0))
        .map_err(|_| anyhow!("FileInputStream.skip0 hook already initialized"))?;
    JAVA_FILE_INPUT_STREAM_AVAILABLE0_ORIGINAL
        .set(cast_hook::<JavaFileInputStreamAvailable0Fn>(
            java_file_input_stream_available0,
        ))
        .map_err(|_| anyhow!("FileInputStream.available0 hook already initialized"))?;
    JAVA_FILE_DESCRIPTOR_CLOSE0_ORIGINAL
        .set(cast_hook::<JavaFileDescriptorClose0Fn>(
            java_file_descriptor_close0,
        ))
        .map_err(|_| anyhow!("FileDescriptor.close0 hook already initialized"))?;

    unsafe { MinHook::enable_all_hooks() }
        .map_err(|status| anyhow!("failed to enable JVM native library hooks: {status:?}"))?;
    JVM_HOOKS_READY
        .set(())
        .map_err(|_| anyhow!("JVM native library hooks already enabled"))?;
    Ok(())
}

unsafe extern "system" fn detour_load_library_ex_w(
    file_name: *const u16,
    file: HANDLE,
    flags: u32,
) -> HMODULE {
    match resolve_managed_module_from_wide("LoadLibraryExW", file_name) {
        Ok(Some(module)) => module,
        Ok(None) => unsafe {
            LOAD_LIBRARY_EX_W_ORIGINAL
                .get()
                .expect("LoadLibraryExW original missing")(file_name, file, flags)
        },
        Err(_) => {
            unsafe { SetLastError(ERROR_MOD_NOT_FOUND) };
            null::<std_c_void>() as HMODULE
        }
    }
}

unsafe extern "system" fn detour_load_library_w(file_name: *const u16) -> HMODULE {
    match resolve_managed_module_from_wide("LoadLibraryW", file_name) {
        Ok(Some(module)) => module,
        Ok(None) => unsafe {
            LOAD_LIBRARY_W_ORIGINAL
                .get()
                .expect("LoadLibraryW original missing")(file_name)
        },
        Err(_) => {
            unsafe { SetLastError(ERROR_MOD_NOT_FOUND) };
            null::<std_c_void>() as HMODULE
        }
    }
}

unsafe extern "system" fn detour_load_library_ex_a(
    file_name: *const u8,
    file: HANDLE,
    flags: u32,
) -> HMODULE {
    match resolve_managed_module_from_ansi("LoadLibraryExA", file_name) {
        Ok(Some(module)) => module,
        Ok(None) => unsafe {
            LOAD_LIBRARY_EX_A_ORIGINAL
                .get()
                .expect("LoadLibraryExA original missing")(file_name, file, flags)
        },
        Err(_) => {
            unsafe { SetLastError(ERROR_MOD_NOT_FOUND) };
            null::<std_c_void>() as HMODULE
        }
    }
}

unsafe extern "system" fn detour_load_library_a(file_name: *const u8) -> HMODULE {
    match resolve_managed_module_from_ansi("LoadLibraryA", file_name) {
        Ok(Some(module)) => module,
        Ok(None) => unsafe {
            LOAD_LIBRARY_A_ORIGINAL
                .get()
                .expect("LoadLibraryA original missing")(file_name)
        },
        Err(_) => {
            unsafe { SetLastError(ERROR_MOD_NOT_FOUND) };
            null::<std_c_void>() as HMODULE
        }
    }
}

unsafe extern "system" fn detour_java_native_libraries_find_builtin_lib(
    env: *mut jni::sys::JNIEnv,
    class: jclass,
    name: jstring,
) -> jstring {
    let original = JAVA_NATIVE_LIBRARIES_FIND_BUILTIN_LIB_ORIGINAL
        .get()
        .expect("NativeLibraries.findBuiltinLib original missing");
    let Some(registry) = REGISTRY.get() else {
        return unsafe { original(env, class, name) };
    };

    match java_string_to_rust(env, name, "NativeLibraries.findBuiltinLib name") {
        Ok(request) => {
            if managed_library_index_from_request(registry, &request).is_some() {
                log_event(
                    "native-hook.hit",
                    format!(
                        "source=NativeLibraries.findBuiltinLib request={} action=return-null",
                        request
                    ),
                );
                null_mut()
            } else {
                log_event(
                        "native-hook.miss",
                        format!(
                            "source=NativeLibraries.findBuiltinLib request={} action=delegate-to-original-loader",
                            request
                        ),
                    );
                unsafe { original(env, class, name) }
            }
        }
        Err(error) => {
            log_event(
                    "native-hook.error",
                    format!(
                        "source=NativeLibraries.findBuiltinLib error={} action=delegate-to-original-loader",
                        format_error_chain(&error)
                    ),
                );
            unsafe { original(env, class, name) }
        }
    }
}

unsafe extern "system" fn detour_java_winnt_filesystem_get_boolean_attributes0(
    env: *mut jni::sys::JNIEnv,
    file_system: jobject,
    file: jobject,
) -> jint {
    let original = JAVA_WINNT_FILESYSTEM_GET_BOOLEAN_ATTRIBUTES0_ORIGINAL
        .get()
        .expect("WinNTFileSystem.getBooleanAttributes0 original missing");
    let Some(registry) = REGISTRY.get() else {
        return unsafe { original(env, file_system, file) };
    };

    let path = match java_file_path_to_rust(env, file, "WinNTFileSystem.getBooleanAttributes0 file")
    {
        Ok(path) => path,
        Err(error) => {
            log_event(
                    "native-hook.error",
                    format!(
                        "source=WinNTFileSystem.getBooleanAttributes0 error={} action=delegate-to-original-loader",
                        format_error_chain(&error)
                    ),
                );
            return unsafe { original(env, file_system, file) };
        }
    };

    if managed_library_index_from_request(registry, &path).is_some() {
        let attributes = JAVA_IO_BA_EXISTS | JAVA_IO_BA_REGULAR;
        log_event(
            "native-hook.hit",
            format!(
                "source=WinNTFileSystem.getBooleanAttributes0 path={} attributes=0x{:x}",
                path, attributes
            ),
        );
        return attributes;
    }

    match lookup_resource_bytes_by_virtual_path(&path) {
        Ok(Some(_)) => {
            let attributes = JAVA_IO_BA_EXISTS | JAVA_IO_BA_REGULAR;
            log_event(
                    "native-hook.hit",
                    format!(
                        "source=WinNTFileSystem.getBooleanAttributes0 path={} attributes=0x{:x} kind=virtual-resource",
                        path,
                        attributes
                    ),
                );
            return attributes;
        }
        Ok(None) => {}
        Err(error) => {
            log_event(
                    "native-hook.error",
                    format!(
                        "source=WinNTFileSystem.getBooleanAttributes0 path={} error={} action=delegate-to-original-loader",
                        path,
                        error
                    ),
                );
        }
    }

    log_event(
            "native-hook.miss",
            format!(
                "source=WinNTFileSystem.getBooleanAttributes0 path={} action=delegate-to-original-loader",
                path
            ),
        );
    unsafe { original(env, file_system, file) }
}

unsafe extern "system" fn detour_java_winnt_filesystem_get_length0(
    env: *mut jni::sys::JNIEnv,
    file_system: jobject,
    file: jobject,
) -> jlong {
    let original = JAVA_WINNT_FILESYSTEM_GET_LENGTH0_ORIGINAL
        .get()
        .expect("WinNTFileSystem.getLength0 original missing");
    let Some(registry) = REGISTRY.get() else {
        return unsafe { original(env, file_system, file) };
    };

    let path = match java_file_path_to_rust(env, file, "WinNTFileSystem.getLength0 file") {
        Ok(path) => path,
        Err(error) => {
            log_event(
                "native-hook.error",
                format!(
                    "source=WinNTFileSystem.getLength0 error={} action=delegate-to-original-loader",
                    format_error_chain(&error)
                ),
            );
            return unsafe { original(env, file_system, file) };
        }
    };

    if let Some(size_bytes) = registry.file_size_from_request(&path) {
        let length = size_bytes.min(jlong::MAX as u64) as jlong;
        log_event(
            "native-hook.hit",
            format!(
                "source=WinNTFileSystem.getLength0 path={} length={} kind=managed-native",
                path, length
            ),
        );
        return length;
    }

    match lookup_resource_bytes_by_virtual_path(&path) {
        Ok(Some(bytes)) => {
            let length = bytes.len().min(jlong::MAX as usize) as jlong;
            log_event(
                "native-hook.hit",
                format!(
                    "source=WinNTFileSystem.getLength0 path={} length={} kind=virtual-resource",
                    path, length
                ),
            );
            return length;
        }
        Ok(None) => {}
        Err(error) => {
            log_event(
                    "native-hook.error",
                    format!(
                        "source=WinNTFileSystem.getLength0 path={} error={} action=delegate-to-original-loader",
                        path,
                        error
                    ),
                );
        }
    }

    log_event(
        "native-hook.miss",
        format!(
            "source=WinNTFileSystem.getLength0 path={} action=delegate-to-original-loader",
            path
        ),
    );
    unsafe { original(env, file_system, file) }
}

unsafe extern "system" fn detour_java_file_input_stream_open0(
    env: *mut jni::sys::JNIEnv,
    this: jobject,
    path_arg: jstring,
) {
    let original = JAVA_FILE_INPUT_STREAM_OPEN0_ORIGINAL
        .get()
        .expect("FileInputStream.open0 original missing");
    let path = match java_string_to_rust(env, path_arg, "FileInputStream.open0 path") {
        Ok(path) => path,
        Err(error) => {
            log_event(
                "native-hook.error",
                format!(
                    "source=FileInputStream.open0 error={} action=delegate-to-original-loader",
                    format_error_chain(&error)
                ),
            );
            unsafe { original(env, this, path_arg) };
            return;
        }
    };

    match lookup_resource_bytes_by_virtual_path(&path) {
        Ok(Some(bytes)) => {
            match install_virtual_resource_stream(env, this, &path, bytes.as_ref()) {
                Ok(handle) => {
                    log_event(
                        "native-hook.hit",
                        format!(
                            "source=FileInputStream.open0 path={} handle={} kind=virtual-resource",
                            path, handle
                        ),
                    );
                }
                Err(error) => {
                    log_event(
                        "native-hook.error",
                    format!(
                        "source=FileInputStream.open0 path={} error={} action=delegate-to-original-loader",
                        path,
                        format_error_chain(&error)
                    ),
                );
                    unsafe { original(env, this, path_arg) };
                }
            }
        }
        Ok(None) => unsafe { original(env, this, path_arg) },
        Err(error) => {
            log_event(
                    "native-hook.error",
                    format!(
                        "source=FileInputStream.open0 path={} error={} action=delegate-to-original-loader",
                        path,
                        error
                    ),
                );
            unsafe { original(env, this, path_arg) };
        }
    }
}

unsafe extern "system" fn detour_java_file_input_stream_read0(
    env: *mut jni::sys::JNIEnv,
    this: jobject,
) -> jint {
    let original = JAVA_FILE_INPUT_STREAM_READ0_ORIGINAL
        .get()
        .expect("FileInputStream.read0 original missing");
    match read_virtual_resource_stream_byte(env, this) {
        Ok(Some(byte)) => byte as jint,
        Ok(None) => unsafe { original(env, this) },
        Err(error) => {
            log_event(
                "native-hook.error",
                format!(
                    "source=FileInputStream.read0 error={} action=delegate-to-original-loader",
                    format_error_chain(&error)
                ),
            );
            unsafe { original(env, this) }
        }
    }
}

unsafe extern "system" fn detour_java_file_input_stream_read_bytes(
    env: *mut jni::sys::JNIEnv,
    this: jobject,
    byte_array: jbyteArray,
    offset: jint,
    length: jint,
) -> jint {
    let original = JAVA_FILE_INPUT_STREAM_READ_BYTES_ORIGINAL
        .get()
        .expect("FileInputStream.readBytes original missing");
    match read_virtual_resource_stream_bytes(env, this, byte_array, offset, length) {
        Ok(Some(count)) => count,
        Ok(None) => unsafe { original(env, this, byte_array, offset, length) },
        Err(error) => {
            log_event(
                "native-hook.error",
                format!(
                    "source=FileInputStream.readBytes error={} action=delegate-to-original-loader",
                    format_error_chain(&error)
                ),
            );
            unsafe { original(env, this, byte_array, offset, length) }
        }
    }
}

unsafe extern "system" fn detour_java_file_input_stream_length0(
    env: *mut jni::sys::JNIEnv,
    this: jobject,
) -> jlong {
    let original = JAVA_FILE_INPUT_STREAM_LENGTH0_ORIGINAL
        .get()
        .expect("FileInputStream.length0 original missing");
    match virtual_resource_stream_length(env, this) {
        Ok(Some(length)) => {
            log_event(
                "native-hook.hit",
                format!(
                    "source=FileInputStream.length0 length={} kind=virtual-resource",
                    length
                ),
            );
            length
        }
        Ok(None) => unsafe { original(env, this) },
        Err(error) => {
            log_event(
                "native-hook.error",
                format!(
                    "source=FileInputStream.length0 error={} action=delegate-to-original-loader",
                    format_error_chain(&error)
                ),
            );
            unsafe { original(env, this) }
        }
    }
}

unsafe extern "system" fn detour_java_file_input_stream_position0(
    env: *mut jni::sys::JNIEnv,
    this: jobject,
) -> jlong {
    let original = JAVA_FILE_INPUT_STREAM_POSITION0_ORIGINAL
        .get()
        .expect("FileInputStream.position0 original missing");
    match virtual_resource_stream_position(env, this) {
        Ok(Some(position)) => {
            log_event(
                "native-hook.hit",
                format!(
                    "source=FileInputStream.position0 position={} kind=virtual-resource",
                    position
                ),
            );
            position
        }
        Ok(None) => unsafe { original(env, this) },
        Err(error) => {
            log_event(
                "native-hook.error",
                format!(
                    "source=FileInputStream.position0 error={} action=delegate-to-original-loader",
                    format_error_chain(&error)
                ),
            );
            unsafe { original(env, this) }
        }
    }
}

unsafe extern "system" fn detour_java_file_input_stream_skip0(
    env: *mut jni::sys::JNIEnv,
    this: jobject,
    count: jlong,
) -> jlong {
    let original = JAVA_FILE_INPUT_STREAM_SKIP0_ORIGINAL
        .get()
        .expect("FileInputStream.skip0 original missing");
    match skip_virtual_resource_stream(env, this, count) {
        Ok(Some(skipped)) => skipped,
        Ok(None) => unsafe { original(env, this, count) },
        Err(error) => {
            log_event(
                "native-hook.error",
                format!(
                    "source=FileInputStream.skip0 error={} action=delegate-to-original-loader",
                    format_error_chain(&error)
                ),
            );
            unsafe { original(env, this, count) }
        }
    }
}

unsafe extern "system" fn detour_java_file_input_stream_available0(
    env: *mut jni::sys::JNIEnv,
    this: jobject,
) -> jint {
    let original = JAVA_FILE_INPUT_STREAM_AVAILABLE0_ORIGINAL
        .get()
        .expect("FileInputStream.available0 original missing");
    match available_virtual_resource_stream(env, this) {
        Ok(Some(available)) => available,
        Ok(None) => unsafe { original(env, this) },
        Err(error) => {
            log_event(
                "native-hook.error",
                format!(
                    "source=FileInputStream.available0 error={} action=delegate-to-original-loader",
                    format_error_chain(&error)
                ),
            );
            unsafe { original(env, this) }
        }
    }
}

unsafe extern "system" fn detour_java_file_descriptor_close0(
    env: *mut jni::sys::JNIEnv,
    this: jobject,
) {
    let original = JAVA_FILE_DESCRIPTOR_CLOSE0_ORIGINAL
        .get()
        .expect("FileDescriptor.close0 original missing");
    match close_virtual_resource_stream(env, this) {
        Ok(true) => {
            log_event(
                "native-hook.hit",
                "source=FileDescriptor.close0 kind=virtual-resource",
            );
        }
        Ok(false) => unsafe { original(env, this) },
        Err(error) => {
            log_event(
                "native-hook.error",
                format!(
                    "source=FileDescriptor.close0 error={} action=delegate-to-original-loader",
                    format_error_chain(&error)
                ),
            );
            unsafe { original(env, this) };
        }
    }
}

unsafe extern "system" fn detour_java_native_libraries_load(
    env: *mut jni::sys::JNIEnv,
    _class: jclass,
    library_impl: jobject,
    name: jstring,
    _is_builtin: jboolean,
    throw_exception_if_fail: jboolean,
) -> jboolean {
    let original = JAVA_NATIVE_LIBRARIES_LOAD_ORIGINAL
        .get()
        .expect("NativeLibraries.load original missing");
    let Some(registry) = REGISTRY.get() else {
        return unsafe {
            original(
                env,
                _class,
                library_impl,
                name,
                _is_builtin,
                throw_exception_if_fail,
            )
        };
    };

    let request = match java_string_to_rust(env, name, "NativeLibraries.load name") {
        Ok(request) => request,
        Err(error) => {
            log_event(
                "native-hook.error",
                format!(
                    "source=NativeLibraries.load error={} action=delegate-to-original-loader",
                    format_error_chain(&error)
                ),
            );
            return unsafe {
                original(
                    env,
                    _class,
                    library_impl,
                    name,
                    _is_builtin,
                    throw_exception_if_fail,
                )
            };
        }
    };

    let Some(index) = managed_library_index_from_request(registry, &request) else {
        log_event(
            "native-hook.miss",
            format!(
                "source=NativeLibraries.load request={} action=delegate-to-original-loader",
                request
            ),
        );
        return unsafe {
            original(
                env,
                _class,
                library_impl,
                name,
                _is_builtin,
                throw_exception_if_fail,
            )
        };
    };

    let result = (|| -> Result<(HMODULE, jint)> {
        let handle = registry
            .load_by_index(index)
            .with_context(|| format!("failed to resolve managed native {request}"))?
            as HMODULE;
        set_managed_native_library_fields(env, library_impl, handle as jlong, 0)
            .context("failed to write NativeLibraryImpl handle before JNI_OnLoad")?;
        let jni_version = resolve_managed_jni_version(env, registry, index)?;
        set_managed_native_library_fields(env, library_impl, handle as jlong, jni_version)
            .context("failed to write NativeLibraryImpl handle/jniVersion")?;
        Ok((handle, jni_version))
    })();

    match result {
        Ok((handle, jni_version)) => {
            log_event(
                    "native-hook.hit",
                    format!(
                        "source=NativeLibraries.load request={} handle=0x{:x} library={} jni_version=0x{:08x}",
                        request,
                        handle as usize,
                        registry.entry_file_name(index),
                        jni_version
                    ),
                );
            JNI_TRUE
        }
        Err(error) => {
            let _ = clear_managed_native_library_fields(env, library_impl);
            registry.set_cached_jni_version(index, None);
            log_event(
                "native-hook.error",
                format!(
                    "source=NativeLibraries.load request={} error={} action={}",
                    request,
                    format_error_chain(&error),
                    if throw_exception_if_fail == JNI_FALSE {
                        "return-false"
                    } else {
                        "throw-unsatisfied-link-error"
                    }
                ),
            );
            if throw_exception_if_fail != JNI_FALSE {
                let _ = throw_unsatisfied_link_error(env, &format_error_chain(&error));
            }
            JNI_FALSE
        }
    }
}

unsafe extern "system" fn detour_java_native_libraries_unload(
    env: *mut jni::sys::JNIEnv,
    _class: jclass,
    name: jstring,
    _is_builtin: jboolean,
    handle: jlong,
) {
    let original = JAVA_NATIVE_LIBRARIES_UNLOAD_ORIGINAL
        .get()
        .expect("NativeLibraries.unload original missing");
    let Some(registry) = REGISTRY.get() else {
        unsafe { original(env, _class, name, _is_builtin, handle) };
        return;
    };

    if !registry.is_managed_handle(handle as HMODULE) {
        unsafe { original(env, _class, name, _is_builtin, handle) };
        return;
    }

    let Some(index) = registry.lookup_index_by_handle(handle as HMODULE) else {
        unsafe { original(env, _class, name, _is_builtin, handle) };
        return;
    };

    match invoke_jni_lifecycle_hook(env, registry, index, "JNI_OnUnload") {
        Ok(_) => {
            registry.set_cached_jni_version(index, None);
            let request = java_string_to_rust(env, name, "NativeLibraries.unload name")
                .unwrap_or_else(|_| registry.entry_file_name(index).to_owned());
            log_event(
                "native-hook.hit",
                format!(
                    "source=NativeLibraries.unload request={} handle=0x{:x} library={}",
                    request,
                    handle as usize,
                    registry.entry_file_name(index)
                ),
            );
        }
        Err(error) => {
            log_event(
                    "native-hook.error",
                    format!(
                        "source=NativeLibraries.unload handle=0x{:x} library={} error={} action=keep-managed-module-loaded",
                        handle as usize,
                        registry.entry_file_name(index),
                        format_error_chain(&error)
                    ),
                );
        }
    }
}

unsafe extern "system" fn detour_java_native_library_find_entry0(
    env: *mut jni::sys::JNIEnv,
    _class: jclass,
    handle: jlong,
    name: jstring,
) -> jlong {
    let original = JAVA_NATIVE_LIBRARY_FIND_ENTRY0_ORIGINAL
        .get()
        .expect("NativeLibrary.findEntry0 original missing");
    let Some(registry) = REGISTRY.get() else {
        return unsafe { original(env, _class, handle, name) };
    };

    if !registry.is_managed_handle(handle as HMODULE) {
        return unsafe { original(env, _class, handle, name) };
    }

    let symbol_name = match java_string_to_rust(env, name, "NativeLibrary.findEntry0 symbol") {
        Ok(symbol_name) => symbol_name,
        Err(error) => {
            log_event(
                    "native-hook.error",
                    format!(
                        "source=NativeLibrary.findEntry0 handle=0x{:x} error={} action=delegate-to-original-loader",
                        handle as usize,
                        format_error_chain(&error)
                    ),
                );
            return unsafe { original(env, _class, handle, name) };
        }
    };

    if let Some(resolved) = registry.resolve_symbol_for_handle(handle as HMODULE, &symbol_name) {
        log_event(
                "native-hook.hit",
                format!(
                    "source=NativeLibrary.findEntry0 handle=0x{:x} symbol={} resolved_symbol={} library={} address=0x{:x}",
                    handle as usize,
                    symbol_name,
                    resolved.symbol_name,
                    registry.entry_file_name(resolved.index),
                    resolved.address
                ),
            );
        return resolved.address as jlong;
    }

    log_event(
            "native-hook.miss",
            format!(
                "source=NativeLibrary.findEntry0 handle=0x{:x} symbol={} action=delegate-to-original-loader",
                handle as usize,
                symbol_name
            ),
        );
    unsafe { original(env, _class, handle, name) }
}

unsafe extern "system" fn detour_jvm_load_library(
    file_name: *const i8,
    throw_exception: jboolean,
) -> *mut std_c_void {
    match resolve_managed_module_from_ansi("JVM_LoadLibrary", file_name.cast()) {
        Ok(Some(module)) => module,
        Ok(None) => {
            let original = JVM_LOAD_LIBRARY_ORIGINAL
                .get()
                .expect("JVM_LoadLibrary original missing");
            unsafe { original(file_name, throw_exception) }
        }
        Err(error) => {
            log_event(
                "native-hook.error",
                format!(
                    "source=JVM_LoadLibrary request={} error={} action=delegate-to-original-loader",
                    ansi_ptr_to_string_lossy(file_name.cast()),
                    format_error_chain(&error)
                ),
            );
            let original = JVM_LOAD_LIBRARY_ORIGINAL
                .get()
                .expect("JVM_LoadLibrary original missing");
            unsafe { original(file_name, throw_exception) }
        }
    }
}

unsafe extern "system" fn detour_jvm_find_library_entry(
    handle: *mut std_c_void,
    proc_name: *const i8,
) -> *mut std_c_void {
    let Some(registry) = REGISTRY.get() else {
        let original = JVM_FIND_LIBRARY_ENTRY_ORIGINAL
            .get()
            .expect("JVM_FindLibraryEntry original missing");
        return unsafe { original(handle, proc_name) };
    };

    let proc_name_string = ansi_ptr_to_string_lossy(proc_name.cast());
    if let Some(resolved) = registry.resolve_symbol_for_handle(handle as HMODULE, &proc_name_string)
    {
        log_event(
                "native-hook.hit",
                format!(
                    "source=JVM_FindLibraryEntry handle=0x{:x} symbol={} resolved_symbol={} library={} address=0x{:x}",
                    handle as usize,
                    proc_name_string,
                    resolved.symbol_name,
                    registry.entry_file_name(resolved.index),
                    resolved.address
                ),
            );
        return resolved.address as *mut std_c_void;
    }

    log_event(
            "native-hook.miss",
            format!(
                "source=JVM_FindLibraryEntry handle=0x{:x} symbol={} action=delegate-to-original-loader",
                handle as usize,
                proc_name_string
            ),
        );
    let original = JVM_FIND_LIBRARY_ENTRY_ORIGINAL
        .get()
        .expect("JVM_FindLibraryEntry original missing");
    unsafe { original(handle, proc_name) }
}

unsafe extern "system" fn detour_get_proc_address(
    module: HMODULE,
    proc_name: *const u8,
) -> FARPROC {
    if let Some(registry) = REGISTRY.get()
        && let Some(proc_address) = registry.get_proc_address(module, proc_name)
    {
        if proc_address.is_none() {
            unsafe { SetLastError(ERROR_PROC_NOT_FOUND) };
        }
        return proc_address;
    }

    unsafe {
        GET_PROC_ADDRESS_ORIGINAL
            .get()
            .expect("GetProcAddress original missing")(module, proc_name)
    }
}

unsafe extern "system" fn detour_free_library(module: HMODULE) -> BOOL {
    if let Some(registry) = REGISTRY.get() && registry.is_managed_handle(module) {
        return 1;
    }

    unsafe {
        FREE_LIBRARY_ORIGINAL
            .get()
            .expect("FreeLibrary original missing")(module)
    }
}

pub(super) extern "C" fn custom_load_library(
    filename: *const i8,
    user_data: *mut std_c_void,
) -> HCUSTOMMODULE {
    let registry = unsafe { &*(user_data as *const NativeLibraryRegistry) };
    let Ok(request) = (unsafe { ansi_ptr_to_string(filename.cast()) }) else {
        return unsafe { MemoryDefaultLoadLibrary(filename.cast(), user_data) };
    };

    match registry.load_by_request(&request) {
        Ok(Some(module)) => {
            log_event(
                "native-hook.hit",
                format!(
                    "source=MemoryLoadLibraryEx.import request={} handle=0x{:x}",
                    request, module as usize
                ),
            );
            module as HCUSTOMMODULE
        }
        Ok(None) => {
            log_event(
                    "native-hook.miss",
                    format!(
                        "source=MemoryLoadLibraryEx.import request={} action=delegate-to-default-loader",
                        request
                    ),
                );
            unsafe { MemoryDefaultLoadLibrary(filename.cast(), user_data) }
        }
        Err(error) => {
            log_event(
                "native-hook.error",
                format!(
                    "source=MemoryLoadLibraryEx.import request={} error={}",
                    request,
                    format_error_chain(&error)
                ),
            );
            null::<std_c_void>() as HCUSTOMMODULE
        }
    }
}

pub(super) extern "C" fn custom_get_proc_address_raw(
    module: HCUSTOMMODULE,
    proc_name: *const i8,
    user_data: *mut std_c_void,
) -> RawFarproc {
    let registry = unsafe { &*(user_data as *const NativeLibraryRegistry) };
    if let Some(proc_address) = registry.get_proc_address(module as HMODULE, proc_name.cast()) {
        return raw_farproc_from_windows(proc_address);
    }

    unsafe { MemoryDefaultGetProcAddress(module, proc_name.cast(), user_data) }
}

pub(super) extern "C" fn custom_free_library(module: HCUSTOMMODULE, user_data: *mut std_c_void) {
    let registry = unsafe { &*(user_data as *const NativeLibraryRegistry) };
    if registry.is_managed_handle(module as HMODULE) {
        return;
    }

    unsafe { MemoryDefaultFreeLibrary(module, user_data) }
}

fn resolve_managed_module_from_wide(
    source: &str,
    file_name: *const u16,
) -> Result<Option<HMODULE>> {
    let request = unsafe { wide_ptr_to_string(file_name)? };
    resolve_managed_module_request(source, &request)
}

fn resolve_managed_module_from_ansi(source: &str, file_name: *const u8) -> Result<Option<HMODULE>> {
    let request = unsafe { ansi_ptr_to_string(file_name)? };
    resolve_managed_module_request(source, &request)
}

fn resolve_managed_module_request(source: &str, request: &str) -> Result<Option<HMODULE>> {
    let Some(registry) = REGISTRY.get() else {
        return Ok(None);
    };
    let result = registry.load_by_request(request);
    match &result {
        Ok(Some(module)) => {
            log_event(
                "native-hook.hit",
                format!(
                    "source={} request={} handle=0x{:x}",
                    source, request, *module as usize
                ),
            );
        }
        Ok(None) => {
            log_event(
                "native-hook.miss",
                format!(
                    "source={} request={} action=delegate-to-original-loader",
                    source, request
                ),
            );
        }
        Err(error) => {
            log_event(
                "native-hook.error",
                format!(
                    "source={} request={} error={}",
                    source,
                    request,
                    format_error_chain(error)
                ),
            );
        }
    }
    result
}
