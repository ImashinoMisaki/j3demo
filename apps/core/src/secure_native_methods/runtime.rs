use jni::{
    Env, EnvUnowned, JValue,
    errors::{Error, ThrowRuntimeExAndDefault},
    jni_str,
    objects::{JClass, JClassLoader, JObject},
};

use crate::{
    class_loader_native_methods::{
        lookup_primary_resource_bytes, lookup_resource_bytes_by_url_path,
    },
    jni_helpers::{java_string_to_rust, resolve_class_name},
};

use super::links::lookup_url_connection_binary_name;

pub(super) extern "system" fn open_connection_native<'local>(
    mut unowned_env: EnvUnowned<'local>,
    this: JObject<'local>,
    url: JObject<'local>,
) -> JObject<'local> {
    unowned_env
        .with_env(|env| open_connection_impl(env, &this, url))
        .resolve::<ThrowRuntimeExAndDefault>()
}

pub(super) extern "system" fn get_input_stream_native<'local>(
    mut unowned_env: EnvUnowned<'local>,
    this: JObject<'local>,
) -> JObject<'local> {
    unowned_env
        .with_env(|env| get_input_stream_impl(env, &this))
        .resolve::<ThrowRuntimeExAndDefault>()
}

fn open_connection_impl<'local>(
    env: &mut Env<'local>,
    this: &JObject<'local>,
    url: JObject<'local>,
) -> Result<JObject<'local>, Error> {
    let connection_class = load_peer_connection_class(env, this)?;
    env.new_object(
        &connection_class,
        jni::jni_sig!("(Ljava/net/URL;)V"),
        &[JValue::from(&url)],
    )
}

fn get_input_stream_impl<'local>(
    env: &mut Env<'local>,
    this: &JObject<'local>,
) -> Result<JObject<'local>, Error> {
    let url = env
        .call_method(
            this,
            jni_str!("getURL"),
            jni::jni_sig!("()Ljava/net/URL;"),
            &[],
        )?
        .l()?;
    let url_path = env
        .call_method(
            &url,
            jni_str!("getPath"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;
    let url_path = java_string_to_rust(env, url_path)?;
    if let Some(resource_bytes) = lookup_resource_bytes_by_url_path(&url_path)? {
        let bytes = env.byte_array_from_slice(&resource_bytes)?;
        return env.new_object(
            jni_str!("java/io/ByteArrayInputStream"),
            jni::jni_sig!("([B)V"),
            &[JValue::from(&bytes)],
        );
    }
    let resource_name = url_path.trim_start_matches('/');
    if let Some(resource_bytes) = lookup_primary_resource_bytes(resource_name)? {
        let bytes = env.byte_array_from_slice(&resource_bytes)?;
        return env.new_object(
            jni_str!("java/io/ByteArrayInputStream"),
            jni::jni_sig!("([B)V"),
            &[JValue::from(&bytes)],
        );
    }

    let url_as_string = env
        .call_method(
            &url,
            jni_str!("toString"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;
    let payload = format!(
        "secure-payload:{}",
        java_string_to_rust(env, url_as_string)?
    );
    let bytes = env.byte_array_from_slice(payload.as_bytes())?;
    env.new_object(
        jni_str!("java/io/ByteArrayInputStream"),
        jni::jni_sig!("([B)V"),
        &[JValue::from(&bytes)],
    )
}

fn load_peer_connection_class<'local>(
    env: &mut Env<'local>,
    this: &JObject<'local>,
) -> Result<JClass<'local>, Error> {
    let this_class = env
        .call_method(
            this,
            jni_str!("getClass"),
            jni::jni_sig!("()Ljava/lang/Class;"),
            &[],
        )?
        .l()?;
    let stream_handler_binary_name = resolve_class_name(env, &this_class)?;
    let binary_name = lookup_url_connection_binary_name(&stream_handler_binary_name)?;
    let loader = env
        .call_method(
            &this_class,
            jni_str!("getClassLoader"),
            jni::jni_sig!("()Ljava/lang/ClassLoader;"),
            &[],
        )?
        .l()?;
    let loader = JClassLoader::cast_local(env, loader)?;
    let class_name = env.new_string(binary_name)?;
    loader.load_class(env, class_name)
}
