use super::*;

pub(super) fn with_jni_env<T, F>(env_ptr: *mut jni::sys::JNIEnv, callback: F) -> Result<T>
where
    F: for<'local> FnOnce(&mut Env<'local>) -> Result<T>,
{
    let mut unowned_env = unsafe { EnvUnowned::from_raw(env_ptr) };
    match unowned_env.with_env(callback).into_outcome() {
        Outcome::Ok(value) => Ok(value),
        Outcome::Err(error) => Err(error),
        Outcome::Panic(_) => Err(anyhow!("panic while interacting with JNI state")),
    }
}

pub(super) fn java_string_to_rust(
    env_ptr: *mut jni::sys::JNIEnv,
    value: jstring,
    label: &str,
) -> Result<String> {
    if value.is_null() {
        bail!("{label} JNI string pointer is null");
    }

    with_jni_env(env_ptr, |env| {
        let value = std::mem::ManuallyDrop::new(unsafe { JString::from_raw(env, value) });
        value
            .try_to_string(env)
            .with_context(|| format!("failed to read {label} JNI string"))
    })
}

pub(super) fn java_file_path_to_rust(
    env_ptr: *mut jni::sys::JNIEnv,
    file: jobject,
    label: &str,
) -> Result<String> {
    if file.is_null() {
        bail!("{label} JNI file object pointer is null");
    }

    with_jni_env(env_ptr, |env| {
        let file = std::mem::ManuallyDrop::new(unsafe { JObject::from_raw(env, file) });
        let path_value = env
            .get_field(
                &*file,
                JNIString::new("path"),
                jni::jni_sig!("Ljava/lang/String;"),
            )
            .with_context(|| format!("failed to read {label} File.path field"))?;
        let path_object = path_value
            .l()
            .with_context(|| format!("{label} File.path is not a java.lang.String"))?;
        if path_object.is_null() {
            bail!("{label} File.path is null");
        }
        let path_string = unsafe { JString::from_raw(env, path_object.into_raw() as jstring) };
        path_string
            .try_to_string(env)
            .with_context(|| format!("failed to decode {label} File.path"))
    })
}

pub(super) fn throw_unsatisfied_link_error(
    env_ptr: *mut jni::sys::JNIEnv,
    message: &str,
) -> Result<()> {
    with_jni_env(env_ptr, |env| {
        let exception_class = env
            .find_class(JNIString::new("java/lang/UnsatisfiedLinkError"))
            .context("failed to resolve UnsatisfiedLinkError class")?;
        let message = JNIString::new(message);
        env.throw_new(&exception_class, &message)
            .context("failed to throw UnsatisfiedLinkError")?;
        Ok(())
    })
}

pub(super) fn set_managed_native_library_fields(
    env_ptr: *mut jni::sys::JNIEnv,
    library_impl: jobject,
    handle: jlong,
    jni_version: jint,
) -> Result<()> {
    if library_impl.is_null() {
        bail!("NativeLibraryImpl object pointer is null");
    }

    with_jni_env(env_ptr, |env| {
        let library_impl =
            std::mem::ManuallyDrop::new(unsafe { JObject::from_raw(env, library_impl) });
        env.set_field(
            &*library_impl,
            JNIString::new("handle"),
            jni::jni_sig!("J"),
            JValue::Long(handle),
        )
        .context("failed to set NativeLibraryImpl.handle")?;
        env.set_field(
            &*library_impl,
            JNIString::new("jniVersion"),
            jni::jni_sig!("I"),
            JValue::Int(jni_version),
        )
        .context("failed to set NativeLibraryImpl.jniVersion")?;
        Ok(())
    })
}

pub(super) fn clear_managed_native_library_fields(
    env_ptr: *mut jni::sys::JNIEnv,
    library_impl: jobject,
) -> Result<()> {
    set_managed_native_library_fields(env_ptr, library_impl, 0, 0)
}

fn is_supported_jni_version(version: jint) -> bool {
    matches!(
        version,
        JNI_VERSION_1_1
            | JNI_VERSION_1_2
            | JNI_VERSION_1_4
            | JNI_VERSION_1_6
            | JNI_VERSION_1_8
            | JNI_VERSION_9
            | JNI_VERSION_10
            | JNI_VERSION_19
            | JNI_VERSION_20
            | JNI_VERSION_21
            | JNI_VERSION_24
    )
}

pub(super) fn invoke_jni_lifecycle_hook(
    env_ptr: *mut jni::sys::JNIEnv,
    registry: &NativeLibraryRegistry,
    index: usize,
    base_symbol: &str,
) -> Result<Option<jint>> {
    let Some(resolved) = registry.resolve_jni_lifecycle_symbol(index, base_symbol) else {
        return Ok(None);
    };

    with_jni_env(env_ptr, |env| {
        let java_vm = env
            .get_java_vm()
            .context("failed to resolve JavaVM for managed native lifecycle hook")?;
        let java_vm = java_vm.get_raw() as *mut RawJavaVm;

        if base_symbol == "JNI_OnLoad" {
            type JniOnLoadFn = unsafe extern "system" fn(*mut RawJavaVm, *mut std_c_void) -> jint;
            let hook: JniOnLoadFn = unsafe { std::mem::transmute(resolved.address) };
            let version = unsafe { hook(java_vm, null_mut()) };
            if env.exception_check() {
                bail!(
                    "managed native {} raised a Java exception during JNI_OnLoad",
                    registry.entry_file_name(index)
                );
            }
            return Ok(Some(version));
        }

        type JniOnUnloadFn = unsafe extern "system" fn(*mut RawJavaVm, *mut std_c_void);
        let hook: JniOnUnloadFn = unsafe { std::mem::transmute(resolved.address) };
        unsafe { hook(java_vm, null_mut()) };
        if env.exception_check() {
            bail!(
                "managed native {} raised a Java exception during JNI_OnUnload",
                registry.entry_file_name(index)
            );
        }
        Ok(None)
    })
}

pub(super) fn resolve_managed_jni_version(
    env_ptr: *mut jni::sys::JNIEnv,
    registry: &NativeLibraryRegistry,
    index: usize,
) -> Result<jint> {
    if let Some(version) = registry.cached_jni_version(index) {
        return Ok(version);
    }

    let version = invoke_jni_lifecycle_hook(env_ptr, registry, index, "JNI_OnLoad")?
        .unwrap_or(JNI_VERSION_1_1);
    if !is_supported_jni_version(version) {
        bail!(
            "unsupported JNI version 0x{version:08x} required by {}",
            registry.entry_file_name(index)
        );
    }
    registry.set_cached_jni_version(index, Some(version));
    Ok(version)
}

pub(super) fn managed_library_index_from_request(
    registry: &NativeLibraryRegistry,
    request: &str,
) -> Option<usize> {
    registry.lookup_managed_index(request)
}
