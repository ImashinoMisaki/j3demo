use std::ffi::c_void;

use anyhow::Context;
use jni::{Env, NativeMethod, jni_str, objects::JClass};

use super::runtime::{get_input_stream_native, open_connection_native};

const SECURE_STREAM_HANDLER_METHODS: &[NativeMethod] = &[unsafe {
    NativeMethod::from_raw_parts(
        jni_str!("openConnection"),
        jni_str!("(Ljava/net/URL;)Ljava/net/URLConnection;"),
        open_connection_native as *mut c_void,
    )
}];

const SECURE_URL_CONNECTION_METHODS: &[NativeMethod] = &[unsafe {
    NativeMethod::from_raw_parts(
        jni_str!("getInputStream"),
        jni_str!("()Ljava/io/InputStream;"),
        get_input_stream_native as *mut c_void,
    )
}];

pub(crate) fn register_secure_stream_handler_natives(
    env: &mut Env<'_>,
    class: &JClass<'_>,
) -> anyhow::Result<()> {
    unsafe {
        env.register_native_methods(class, SECURE_STREAM_HANDLER_METHODS)
            .context("failed to register generated URLStreamHandler natives")?;
    }
    Ok(())
}

pub(crate) fn register_secure_url_connection_natives(
    env: &mut Env<'_>,
    class: &JClass<'_>,
) -> anyhow::Result<()> {
    unsafe {
        env.register_native_methods(class, SECURE_URL_CONNECTION_METHODS)
            .context("failed to register generated URLConnection natives")?;
    }
    Ok(())
}
