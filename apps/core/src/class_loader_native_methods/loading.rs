use jni::{
    Env, EnvUnowned, JValue,
    errors::{Error, ThrowRuntimeExAndDefault},
    jni_str,
    objects::{JClassLoader, JObject, JString},
    strings::JNIString,
};

use super::memory::lookup_class_bytes;
use crate::launch_logging::log_event;

pub(super) extern "system" fn load_class_native<'local>(
    mut unowned_env: EnvUnowned<'local>,
    this: JObject<'local>,
    name: JObject<'local>,
) -> JObject<'local> {
    unowned_env
        .with_env(|env| load_class_impl(env, &this, name))
        .resolve::<ThrowRuntimeExAndDefault>()
}

pub(super) extern "system" fn find_class_native<'local>(
    mut unowned_env: EnvUnowned<'local>,
    this: JObject<'local>,
    name: JObject<'local>,
) -> JObject<'local> {
    unowned_env
        .with_env(|env| find_class_impl(env, &this, name))
        .resolve::<ThrowRuntimeExAndDefault>()
}

fn load_class_impl<'local>(
    env: &mut Env<'local>,
    this: &JObject<'local>,
    name: JObject<'local>,
) -> Result<JObject<'local>, Error> {
    let name = JString::cast_local(env, name)?;
    let binary_name = name.try_to_string(env)?;
    trace_class_loading("class-loader.loadClass.request", &binary_name, "requested");
    if let Some(class) = find_loaded_class(env, this, &name)? {
        trace_class_loading("class-loader.loadClass.hit", &binary_name, "already-loaded");
        return Ok(class);
    }

    if should_delegate_to_parent_first(&binary_name) {
        trace_class_loading(
            "class-loader.loadClass.delegate",
            &binary_name,
            "parent-first",
        );
        return load_from_system_class_loader(env, &name);
    }

    if let Some(class) = define_local_class(env, this, &binary_name)? {
        trace_class_loading(
            "class-loader.loadClass.define",
            &binary_name,
            "defined-local",
        );
        return Ok(class);
    }

    trace_class_loading(
        "class-loader.loadClass.delegate",
        &binary_name,
        "fallback-to-system",
    );
    load_from_system_class_loader(env, &name)
}

fn find_class_impl<'local>(
    env: &mut Env<'local>,
    this: &JObject<'local>,
    name: JObject<'local>,
) -> Result<JObject<'local>, Error> {
    let name = JString::cast_local(env, name)?;
    let binary_name = name.try_to_string(env)?;
    trace_class_loading("class-loader.findClass.request", &binary_name, "requested");
    if let Some(class) = find_loaded_class(env, this, &name)? {
        trace_class_loading("class-loader.findClass.hit", &binary_name, "already-loaded");
        return Ok(class);
    }

    if let Some(class) = define_local_class(env, this, &binary_name)? {
        trace_class_loading(
            "class-loader.findClass.define",
            &binary_name,
            "defined-local",
        );
        return Ok(class);
    }

    trace_class_loading("class-loader.findClass.miss", &binary_name, "not-found");
    throw_class_not_found(env, &binary_name)
}

fn find_loaded_class<'local>(
    env: &mut Env<'local>,
    this: &JObject<'local>,
    name: &JString<'local>,
) -> Result<Option<JObject<'local>>, Error> {
    let loaded_class = env
        .call_method(
            this,
            jni_str!("findLoadedClass"),
            jni::jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
            &[JValue::from(name)],
        )?
        .l()?;
    if loaded_class.is_null() {
        Ok(None)
    } else {
        Ok(Some(loaded_class))
    }
}

fn define_local_class<'local>(
    env: &mut Env<'local>,
    this: &JObject<'local>,
    binary_name: &str,
) -> Result<Option<JObject<'local>>, Error> {
    let Some(class_bytes) = lookup_class_bytes(binary_name)? else {
        return Ok(None);
    };

    let loader_ref = env.new_local_ref(this)?;
    let loader = JClassLoader::cast_local(env, loader_ref)?;
    let internal_name = JNIString::from(binary_name.replace('.', "/"));
    let class = env.define_class(Some(internal_name), &loader, &class_bytes)?;
    Ok(Some(class.into()))
}

fn load_from_system_class_loader<'local>(
    env: &mut Env<'local>,
    name: &JString<'local>,
) -> Result<JObject<'local>, Error> {
    let system_loader = JClassLoader::get_system_class_loader(env)?;
    env.call_method(
        &system_loader,
        jni_str!("loadClass"),
        jni::jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
        &[JValue::from(name)],
    )?
    .l()
}

fn should_delegate_to_parent_first(binary_name: &str) -> bool {
    binary_name.starts_with('[')
        || binary_name.starts_with("java.")
        || binary_name.starts_with("javax.")
        || binary_name.starts_with("jdk.")
        || binary_name.starts_with("sun.")
        || binary_name.starts_with("com.sun.")
        || binary_name.starts_with("org.w3c.dom.")
        || binary_name.starts_with("org.xml.sax.")
}

fn throw_class_not_found<'local>(
    env: &mut Env<'local>,
    binary_name: &str,
) -> Result<JObject<'local>, Error> {
    env.throw_new(
        jni_str!("java/lang/ClassNotFoundException"),
        JNIString::from(binary_name),
    )?;
    Err(Error::JavaException)
}

fn trace_class_loading(stage: &str, binary_name: &str, action: &str) {
    if should_trace_class_loading(binary_name) {
        log_event(stage, format!("name={} action={}", binary_name, action));
    }
}

fn should_trace_class_loading(binary_name: &str) -> bool {
    matches!(
        binary_name,
        "dev.diona.cl.InjectionAPI"
            | "net.minecraft.client.main.Main"
            | "bib"
            | "ns"
            | "oo"
            | "chd"
    )
}
