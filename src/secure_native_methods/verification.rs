use anyhow::Context;
use jni::{Env, JValue, jni_str, objects::JClass};

use crate::jni_helpers::resolve_class_name;

pub(crate) fn verify_secure_classes<'local>(
    env: &mut Env<'local>,
    handler_class: &JClass<'local>,
) -> anyhow::Result<Vec<String>> {
    let handler = env
        .new_object(handler_class, jni::jni_sig!("()V"), &[])
        .context("failed to instantiate generated URLStreamHandler subclass")?;
    let protocol = env.new_string("secure")?;
    let host = env.new_string("example.test")?;
    let file = env.new_string("/payload")?;
    let url = env
        .new_object(
            jni_str!("java/net/URL"),
            jni::jni_sig!("(Ljava/lang/String;Ljava/lang/String;ILjava/lang/String;Ljava/net/URLStreamHandler;)V"),
            &[
                JValue::from(&protocol),
                JValue::from(&host),
                JValue::Int(-1),
                JValue::from(&file),
                JValue::from(&handler),
            ],
        )
        .context("failed to construct URL with generated URLStreamHandler subclass")?;

    let connection = env
        .call_method(
            &url,
            jni_str!("openConnection"),
            jni::jni_sig!("()Ljava/net/URLConnection;"),
            &[],
        )?
        .l()
        .context("URL.openConnection did not return URLConnection")?;
    env.call_method(&connection, jni_str!("connect"), jni::jni_sig!("()V"), &[])
        .context("failed to call generated URLConnection.connect")?;

    let connection_class = env
        .call_method(
            &connection,
            jni_str!("getClass"),
            jni::jni_sig!("()Ljava/lang/Class;"),
            &[],
        )?
        .l()
        .context("URLConnection.getClass did not return Class")?;
    let connection_class_name = resolve_class_name(env, &connection_class)
        .context("failed to resolve generated URLConnection runtime class name")?;

    let input_stream = env
        .call_method(
            &connection,
            jni_str!("getInputStream"),
            jni::jni_sig!("()Ljava/io/InputStream;"),
            &[],
        )?
        .l()
        .context("generated URLConnection.getInputStream did not return InputStream")?;
    let bytes = env
        .call_method(
            &input_stream,
            jni_str!("readAllBytes"),
            jni::jni_sig!("()[B"),
            &[],
        )?
        .l()
        .context("InputStream.readAllBytes did not return byte[]")?;
    let bytes = jni::objects::JByteArray::cast_local(env, bytes)?;
    let payload = String::from_utf8(
        env.convert_byte_array(&bytes)
            .context("failed to copy payload bytes")?,
    )
    .context("payload bytes were not valid UTF-8")?;

    let handler_class_name = resolve_class_name(env, handler_class)
        .context("failed to resolve generated URLStreamHandler runtime class name")?;

    Ok(vec![
        format!("handler class -> {handler_class_name}"),
        format!("connection class -> {connection_class_name}"),
        format!("input stream payload -> {payload}"),
    ])
}
