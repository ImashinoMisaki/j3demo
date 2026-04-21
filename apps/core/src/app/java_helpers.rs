use anyhow::{Context, Result};
use jni::{
    Env, JValue,
    objects::{JClass, JClassLoader, JObject},
};

use crate::{
    jni_helpers::{java_string_to_rust, resolve_class_name},
    launch_logging::log_event,
};

pub(super) fn define_class<'local>(
    env: &mut Env<'local>,
    loader: &JClassLoader<'local>,
    bytes: &[u8],
    binary_name: &str,
) -> Result<JClass<'local>> {
    env.define_class(Option::<&jni::strings::JNIStr>::None, loader, bytes)
        .with_context(|| format!("failed to define {binary_name}"))
}

pub(super) fn build_java_string_array<'local>(
    env: &mut Env<'local>,
    arguments: &[String],
) -> Result<jni::objects::JObjectArray<'local>> {
    let array = env
        .new_object_array(
            arguments.len() as i32,
            jni::jni_str!("java/lang/String"),
            JObject::null(),
        )
        .context("failed to allocate Java String[]")?;

    for (index, argument) in arguments.iter().enumerate() {
        let java_argument = env
            .new_string(argument)
            .with_context(|| format!("failed to allocate Java argument at index {index}"))?;
        array
            .set_element(env, index, java_argument)
            .with_context(|| format!("failed to store Java argument at index {index}"))?;
    }

    Ok(array)
}

pub(super) fn instantiate_generated_class_loader<'local>(
    env: &mut Env<'local>,
    class_loader_class: &JClass<'local>,
    system_loader: &JClassLoader<'local>,
) -> Result<JClassLoader<'local>> {
    let class_class = env
        .find_class(jni::jni_str!("java/lang/Class"))
        .context("failed to resolve java.lang.Class for loader instantiation")?;
    let constructor_param_types = env
        .new_object_array(1, &class_class, JObject::null())
        .context("failed to allocate generated ClassLoader constructor parameter array")?;
    let class_loader_parameter_type = env
        .find_class(jni::jni_str!("java/lang/ClassLoader"))
        .context("failed to resolve java.lang.ClassLoader constructor parameter type")?;
    constructor_param_types
        .set_element(env, 0, &class_loader_parameter_type)
        .context("failed to store generated ClassLoader constructor parameter type")?;

    let constructor = env
        .call_method(
            class_loader_class,
            jni::jni_str!("getDeclaredConstructor"),
            jni::jni_sig!("([Ljava/lang/Class;)Ljava/lang/reflect/Constructor;"),
            &[JValue::from(&constructor_param_types)],
        )
        .context("failed to resolve generated ClassLoader constructor")?
        .l()
        .context("failed to unwrap generated ClassLoader constructor")?;

    let object_class = env
        .find_class(jni::jni_str!("java/lang/Object"))
        .context("failed to resolve java.lang.Object for loader instantiation")?;
    let constructor_arguments = env
        .new_object_array(1, &object_class, JObject::null())
        .context("failed to allocate generated ClassLoader constructor argument array")?;
    constructor_arguments
        .set_element(env, 0, system_loader)
        .context("failed to store generated ClassLoader parent loader argument")?;

    let loader_object = env
        .call_method(
            &constructor,
            jni::jni_str!("newInstance"),
            jni::jni_sig!("([Ljava/lang/Object;)Ljava/lang/Object;"),
            &[JValue::from(&constructor_arguments)],
        )
        .context("failed to instantiate generated ClassLoader")?
        .l()
        .context("failed to unwrap generated ClassLoader instance")?;

    JClassLoader::cast_local(env, loader_object)
        .context("failed to cast generated ClassLoader instance")
}

pub(super) fn log_class_loader_details<'local, O>(
    env: &mut Env<'local>,
    class_object: &O,
    stage: &str,
) -> Result<()>
where
    O: AsRef<JObject<'local>>,
{
    let class_name = resolve_class_name(env, class_object)?;
    let loader = env
        .call_method(
            class_object,
            jni::jni_str!("getClassLoader"),
            jni::jni_sig!("()Ljava/lang/ClassLoader;"),
            &[],
        )?
        .l()?;
    let loader_name = if loader.is_null() {
        "<bootstrap>".to_owned()
    } else {
        let loader_class = env
            .call_method(
                &loader,
                jni::jni_str!("getClass"),
                jni::jni_sig!("()Ljava/lang/Class;"),
                &[],
            )?
            .l()?;
        let loader_class_name = resolve_class_name(env, &loader_class)?;
        let loader_text = env
            .call_method(
                &loader,
                jni::jni_str!("toString"),
                jni::jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let loader_text = java_string_to_rust(env, loader_text)?;
        format!("{} {}", loader_class_name, loader_text)
    };
    log_event(
        stage,
        format!("class={} loader={}", class_name, loader_name),
    );
    Ok(())
}
