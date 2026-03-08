use anyhow::{Context, Result};
use jni::{objects::JClassLoader, strings::JNIString};

use super::{
    java_helpers::define_class,
    types::{GeneratedClassReport, RuntimeReport, SecureClassDefinitionResult},
};
use crate::{
    class_loader_native_methods::register_class_loader_natives,
    generated_class_loader::GeneratedClassLoaderArtifact,
    generated_secure_classes::GeneratedSecureClasses,
    jni_helpers::resolve_class_name,
    jvm::{bundled_jvm_dll, create_vm, CreatedVm},
    secure_native_methods::{
        configure_generated_secure_class_links, register_secure_stream_handler_natives,
        register_secure_url_connection_natives, verify_secure_classes,
    },
};

pub fn generate_runtime_report() -> Result<RuntimeReport> {
    let generated_class_loader = GeneratedClassLoaderArtifact::build()?;
    let generated_classes = GeneratedSecureClasses::build()?;
    let created = create_vm()?;
    let (jni_version, env_raw) = created.with_env(|env| Ok((env.version()?, env.get_raw())))?;
    let class_loader_methods = generated_class_loader.method_summaries()?;
    let stream_handler_methods = generated_classes.stream_handler.method_summaries()?;
    let url_connection_methods = generated_classes.url_connection.method_summaries()?;
    let secure_classes =
        define_secure_classes(&created, &generated_class_loader, &generated_classes)?;

    Ok(RuntimeReport {
        jvm_path: bundled_jvm_dll()?.display().to_string(),
        java_vm_pointer: format!("{:p}", created.jvm().get_raw()),
        jni_env_pointer: format!("{:p}", env_raw),
        jni_version: format!("{jni_version:?}"),
        generated_classes: vec![
            GeneratedClassReport {
                internal_name: generated_class_loader.name.internal_name.clone(),
                binary_name: generated_class_loader.name.binary_name.clone(),
                byte_len: generated_class_loader.bytes.len(),
                methods: class_loader_methods,
            },
            GeneratedClassReport {
                internal_name: generated_classes.stream_handler.name.internal_name.clone(),
                binary_name: generated_classes.stream_handler.name.binary_name.clone(),
                byte_len: generated_classes.stream_handler.bytes.len(),
                methods: stream_handler_methods,
            },
            GeneratedClassReport {
                internal_name: generated_classes.url_connection.name.internal_name.clone(),
                binary_name: generated_classes.url_connection.name.binary_name.clone(),
                byte_len: generated_classes.url_connection.bytes.len(),
                methods: url_connection_methods,
            },
        ],
        secure_classes,
    })
}

fn define_secure_classes(
    created: &CreatedVm,
    generated_class_loader: &GeneratedClassLoaderArtifact,
    generated_classes: &GeneratedSecureClasses,
) -> Result<SecureClassDefinitionResult> {
    configure_generated_secure_class_links(
        &generated_classes.stream_handler.name.binary_name,
        &generated_classes.url_connection.name.binary_name,
    )
    .context("failed to configure generated secure class links")?;

    created.with_env(|env| {
        let system_loader = JClassLoader::get_system_class_loader(env)
            .context("failed to get system class loader")?;
        let class_loader_internal_name =
            JNIString::from(generated_class_loader.name.internal_name.as_str());
        let class_loader_class = env
            .define_class(
                Some(class_loader_internal_name),
                &system_loader,
                &generated_class_loader.bytes,
            )
            .context("failed to define generated ClassLoader subclass")?;
        register_class_loader_natives(env, &class_loader_class)?;

        let url_connection_class = define_class(
            env,
            &system_loader,
            &generated_classes.url_connection.bytes,
            &generated_classes.url_connection.name.binary_name,
        )
        .context("failed to define generated URLConnection subclass")?;
        register_secure_url_connection_natives(env, &url_connection_class)?;

        let stream_handler_class = define_class(
            env,
            &system_loader,
            &generated_classes.stream_handler.bytes,
            &generated_classes.stream_handler.name.binary_name,
        )
        .context("failed to define generated URLStreamHandler subclass")?;
        register_secure_stream_handler_natives(env, &stream_handler_class)?;

        Ok(SecureClassDefinitionResult {
            class_loader_name: resolve_class_name(env, &class_loader_class)
                .context("failed to resolve generated ClassLoader name after DefineClass")?,
            stream_handler_name: resolve_class_name(env, &stream_handler_class)
                .context("failed to resolve generated URLStreamHandler name after DefineClass")?,
            url_connection_name: resolve_class_name(env, &url_connection_class)
                .context("failed to resolve generated URLConnection name after DefineClass")?,
            native_check_results: verify_secure_classes(env, &stream_handler_class)
                .context("failed to verify generated URLStreamHandler/URLConnection natives")?,
        })
    })
}
