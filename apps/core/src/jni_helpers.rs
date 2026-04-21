use jni::{
    Env,
    errors::Error,
    jni_str,
    objects::{JObject, JString},
};

pub(crate) fn resolve_class_name<'local, O>(
    env: &mut Env<'local>,
    class_object: &O,
) -> Result<String, Error>
where
    O: AsRef<JObject<'local>>,
{
    let class_name = env
        .call_method(
            class_object,
            jni_str!("getName"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;
    java_string_to_rust(env, class_name)
}

pub(crate) fn java_string_to_rust<'local>(
    env: &mut Env<'local>,
    value: JObject<'local>,
) -> Result<String, Error> {
    let value = JString::cast_local(env, value)?;
    value.try_to_string(env)
}
