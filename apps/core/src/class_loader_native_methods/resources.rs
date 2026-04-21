use jni::{
    Env, EnvUnowned, JValue,
    errors::{Error, ThrowRuntimeExAndDefault},
    jni_str,
    objects::{JClassLoader, JObject, JString},
};

use super::memory::InMemoryResource;
use crate::class_loader_native_methods::lookup_resource_entries;
use crate::launch_logging::log_event;

pub(super) extern "system" fn find_resource_native<'local>(
    mut unowned_env: EnvUnowned<'local>,
    this: JObject<'local>,
    name: JObject<'local>,
) -> JObject<'local> {
    unowned_env
        .with_env(|env| find_resource_impl(env, &this, name))
        .resolve::<ThrowRuntimeExAndDefault>()
}

pub(super) extern "system" fn find_resources_native<'local>(
    mut unowned_env: EnvUnowned<'local>,
    this: JObject<'local>,
    name: JObject<'local>,
) -> JObject<'local> {
    unowned_env
        .with_env(|env| find_resources_impl(env, &this, name))
        .resolve::<ThrowRuntimeExAndDefault>()
}

pub(super) extern "system" fn get_resource_native<'local>(
    mut unowned_env: EnvUnowned<'local>,
    this: JObject<'local>,
    name: JObject<'local>,
) -> JObject<'local> {
    unowned_env
        .with_env(|env| get_resource_impl(env, &this, name))
        .resolve::<ThrowRuntimeExAndDefault>()
}

pub(super) extern "system" fn get_resources_native<'local>(
    mut unowned_env: EnvUnowned<'local>,
    this: JObject<'local>,
    name: JObject<'local>,
) -> JObject<'local> {
    unowned_env
        .with_env(|env| get_resources_impl(env, &this, name))
        .resolve::<ThrowRuntimeExAndDefault>()
}

fn find_resource_impl<'local>(
    env: &mut Env<'local>,
    this: &JObject<'local>,
    name: JObject<'local>,
) -> Result<JObject<'local>, Error> {
    let name = JString::cast_local(env, name)?;
    let resource_name = normalize_resource_lookup_name(&name.try_to_string(env)?)
        .ok_or(Error::NullPtr("resource name was empty"))?;
    first_local_resource_url(env, this, &resource_name)
}

fn find_resources_impl<'local>(
    env: &mut Env<'local>,
    this: &JObject<'local>,
    name: JObject<'local>,
) -> Result<JObject<'local>, Error> {
    let name = JString::cast_local(env, name)?;
    let resource_name = normalize_resource_lookup_name(&name.try_to_string(env)?)
        .ok_or(Error::NullPtr("resource name was empty"))?;
    let urls = local_resource_urls(env, this, &resource_name)?;
    enumeration_from_objects(env, urls)
}

fn get_resource_impl<'local>(
    env: &mut Env<'local>,
    this: &JObject<'local>,
    name: JObject<'local>,
) -> Result<JObject<'local>, Error> {
    let name = JString::cast_local(env, name)?;
    let resource_name = normalize_resource_lookup_name(&name.try_to_string(env)?)
        .ok_or(Error::NullPtr("resource name was empty"))?;
    let resource = first_local_resource_url(env, this, &resource_name)?;
    if !resource.is_null() {
        trace_resource_resolution(
            env,
            "class-loader.getResource.local",
            &resource_name,
            &resource,
        )?;
        return Ok(resource);
    }

    let system_loader = JClassLoader::get_system_class_loader(env)?;
    let name = env.new_string(&resource_name)?;
    let resource = env
        .call_method(
            &system_loader,
            jni_str!("getResource"),
            jni::jni_sig!("(Ljava/lang/String;)Ljava/net/URL;"),
            &[JValue::from(&name)],
        )?
        .l()?;
    trace_resource_resolution(
        env,
        "class-loader.getResource.system",
        &resource_name,
        &resource,
    )?;
    Ok(resource)
}

fn get_resources_impl<'local>(
    env: &mut Env<'local>,
    this: &JObject<'local>,
    name: JObject<'local>,
) -> Result<JObject<'local>, Error> {
    let name = JString::cast_local(env, name)?;
    let resource_name = normalize_resource_lookup_name(&name.try_to_string(env)?)
        .ok_or(Error::NullPtr("resource name was empty"))?;
    let urls = local_resource_urls(env, this, &resource_name)?;
    let vector = new_vector(env)?;
    append_objects_to_vector(env, &vector, urls)?;

    let system_loader = JClassLoader::get_system_class_loader(env)?;
    let name = env.new_string(&resource_name)?;
    let enumeration = env
        .call_method(
            &system_loader,
            jni_str!("getResources"),
            jni::jni_sig!("(Ljava/lang/String;)Ljava/util/Enumeration;"),
            &[JValue::from(&name)],
        )?
        .l()?;
    append_enumeration_to_vector(env, &vector, &enumeration)?;
    enumeration_from_vector(env, &vector)
}

fn first_local_resource_url<'local>(
    env: &mut Env<'local>,
    _this: &JObject<'local>,
    resource_name: &str,
) -> Result<JObject<'local>, Error> {
    let entries = lookup_resource_entries(resource_name)?;
    let Some(entry) = entries.first() else {
        return Ok(JObject::null());
    };
    let resource = create_local_resource_url(env, entry)?;
    trace_resource_resolution(
        env,
        "class-loader.findResource.local",
        resource_name,
        &resource,
    )?;
    Ok(resource)
}

fn local_resource_urls<'local>(
    env: &mut Env<'local>,
    _this: &JObject<'local>,
    resource_name: &str,
) -> Result<Vec<JObject<'local>>, Error> {
    let entries = lookup_resource_entries(resource_name)?;
    let mut urls = Vec::with_capacity(entries.len());
    for entry in entries {
        urls.push(create_local_resource_url(env, &entry)?);
    }
    Ok(urls)
}

fn create_local_resource_url<'local>(
    env: &mut Env<'local>,
    entry: &InMemoryResource,
) -> Result<JObject<'local>, Error> {
    let file_path = env.new_string(entry.source_jar_path().display().to_string())?;
    let file = env.new_object(
        jni_str!("java/io/File"),
        jni::jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::from(&file_path)],
    )?;
    let jar_uri = env
        .call_method(
            &file,
            jni_str!("toURI"),
            jni::jni_sig!("()Ljava/net/URI;"),
            &[],
        )?
        .l()?;
    let jar_uri = env
        .call_method(
            &jar_uri,
            jni_str!("toASCIIString"),
            jni::jni_sig!("()Ljava/lang/String;"),
            &[],
        )?
        .l()?;
    let jar_uri = JString::cast_local(env, jar_uri)?;
    let jar_uri = jar_uri.try_to_string(env)?;
    let spec = build_jar_resource_url_spec(&jar_uri, entry.resource_name());
    let spec = env.new_string(spec)?;
    env.new_object(
        jni_str!("java/net/URL"),
        jni::jni_sig!("(Ljava/lang/String;)V"),
        &[JValue::from(&spec)],
    )
}

fn build_jar_resource_url_spec(jar_uri: &str, resource_name: &str) -> String {
    format!(
        "jar:{}!/{}",
        jar_uri,
        percent_encode_jar_entry_path(resource_name)
    )
}

fn percent_encode_jar_entry_path(resource_name: &str) -> String {
    let mut encoded = String::with_capacity(resource_name.len());
    for byte in resource_name.as_bytes() {
        if matches!(byte, b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/')
        {
            encoded.push(char::from(*byte));
        } else {
            use std::fmt::Write;
            let _ = write!(&mut encoded, "%{byte:02X}");
        }
    }
    encoded
}

fn trace_resource_resolution<'local>(
    env: &mut Env<'local>,
    stage: &str,
    resource_name: &str,
    resource: &JObject<'local>,
) -> Result<(), Error> {
    if !should_trace_resource_lookup(resource_name) {
        return Ok(());
    }

    let detail = if resource.is_null() {
        format!("name={} url=<null>", resource_name)
    } else {
        let url_as_string = env
            .call_method(
                resource,
                jni_str!("toString"),
                jni::jni_sig!("()Ljava/lang/String;"),
                &[],
            )?
            .l()?;
        let url_as_string = JString::cast_local(env, url_as_string)?;
        format!(
            "name={} url={}",
            resource_name,
            url_as_string.try_to_string(env)?
        )
    };
    log_event(stage, detail);
    Ok(())
}

fn should_trace_resource_lookup(resource_name: &str) -> bool {
    resource_name == "assets/.mcassetsroot"
        || resource_name == "assets/minecraft/advancements"
        || resource_name.starts_with("assets/minecraft/advancements/")
}

fn normalize_resource_lookup_name(name: &str) -> Option<String> {
    let normalized = name.replace('\\', "/");
    let normalized = normalized.trim_start_matches('/');
    if normalized.is_empty() {
        None
    } else {
        Some(normalized.to_owned())
    }
}

fn new_vector<'local>(env: &mut Env<'local>) -> Result<JObject<'local>, Error> {
    env.new_object(jni_str!("java/util/Vector"), jni::jni_sig!("()V"), &[])
}

fn append_objects_to_vector<'local>(
    env: &mut Env<'local>,
    vector: &JObject<'local>,
    objects: Vec<JObject<'local>>,
) -> Result<(), Error> {
    for object in objects {
        env.call_method(
            vector,
            jni_str!("add"),
            jni::jni_sig!("(Ljava/lang/Object;)Z"),
            &[JValue::from(&object)],
        )?;
    }
    Ok(())
}

fn append_enumeration_to_vector<'local>(
    env: &mut Env<'local>,
    vector: &JObject<'local>,
    enumeration: &JObject<'local>,
) -> Result<(), Error> {
    while env
        .call_method(
            enumeration,
            jni_str!("hasMoreElements"),
            jni::jni_sig!("()Z"),
            &[],
        )?
        .z()?
    {
        let element = env
            .call_method(
                enumeration,
                jni_str!("nextElement"),
                jni::jni_sig!("()Ljava/lang/Object;"),
                &[],
            )?
            .l()?;
        env.call_method(
            vector,
            jni_str!("add"),
            jni::jni_sig!("(Ljava/lang/Object;)Z"),
            &[JValue::from(&element)],
        )?;
    }
    Ok(())
}

fn enumeration_from_objects<'local>(
    env: &mut Env<'local>,
    objects: Vec<JObject<'local>>,
) -> Result<JObject<'local>, Error> {
    let vector = new_vector(env)?;
    append_objects_to_vector(env, &vector, objects)?;
    enumeration_from_vector(env, &vector)
}

fn enumeration_from_vector<'local>(
    env: &mut Env<'local>,
    vector: &JObject<'local>,
) -> Result<JObject<'local>, Error> {
    env.call_static_method(
        jni_str!("java/util/Collections"),
        jni_str!("enumeration"),
        jni::jni_sig!("(Ljava/util/Collection;)Ljava/util/Enumeration;"),
        &[JValue::from(vector)],
    )?
    .l()
}

#[cfg(test)]
mod tests {
    use super::{build_jar_resource_url_spec, percent_encode_jar_entry_path};

    #[test]
    fn jar_resource_url_uses_jar_scheme() {
        let spec = build_jar_resource_url_spec(
            "file:/example/game.jar",
            "assets/minecraft/lang/en_us.lang",
        );
        assert_eq!(
            spec,
            "jar:file:/example/game.jar!/assets/minecraft/lang/en_us.lang"
        );
    }

    #[test]
    fn jar_resource_path_percent_encodes_reserved_bytes() {
        let encoded = percent_encode_jar_entry_path("assets/example name#.txt");
        assert_eq!(encoded, "assets/example%20name%23.txt");
    }
}
