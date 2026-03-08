use anyhow::{Context, Result};
use jni::{
    errors::Error as JniError,
    objects::{JClass, JClassLoader, JThread, JValue},
    strings::JNIString,
    Env,
};

use super::{
    java_helpers::{
        build_java_string_array, define_class, instantiate_generated_class_loader,
        log_class_loader_details,
    },
    types::{LaunchManifest, SecureClassDefinitionResult},
};
use crate::{
    class_loader_native_methods::register_class_loader_natives,
    generated_class_loader::GeneratedClassLoaderArtifact,
    generated_secure_classes::GeneratedSecureClasses,
    jni_helpers::resolve_class_name,
    launch_logging::{log_event, StepTimer},
    secure_native_methods::{
        configure_generated_secure_class_links, register_secure_stream_handler_natives,
        register_secure_url_connection_natives, verify_secure_classes,
    },
};

pub(super) fn launch_main_class(
    env: &mut Env<'_>,
    manifest: &LaunchManifest,
    generated_class_loader: &GeneratedClassLoaderArtifact,
    generated_classes: &GeneratedSecureClasses,
) -> Result<SecureClassDefinitionResult> {
    log_event(
        "main-class.context",
        format!(
            "application_id={} main_class={} arguments={}",
            manifest.application_id,
            manifest.main_class,
            manifest.arguments.len()
        ),
    );

    let secure_link_step = StepTimer::start(
        "generated-secure-links.configure",
        format!(
            "stream_handler={} url_connection={}",
            generated_classes.stream_handler.name.binary_name,
            generated_classes.url_connection.name.binary_name
        ),
    );
    configure_generated_secure_class_links(
        &generated_classes.stream_handler.name.binary_name,
        &generated_classes.url_connection.name.binary_name,
    )
    .context("failed to configure generated secure class links")?;
    secure_link_step.ok("configured generated secure class links");

    let system_loader_step = StepTimer::start(
        "generated-class-loader.parent",
        "resolve system class loader",
    );
    let system_loader =
        JClassLoader::get_system_class_loader(env).context("failed to get system class loader")?;
    system_loader_step.ok("resolved system class loader");
    let class_loader_internal_name =
        JNIString::from(generated_class_loader.name.internal_name.as_str());
    let define_loader_step = StepTimer::start(
        "generated-class-loader.define",
        format!(
            "binary_name={} bytes={}",
            generated_class_loader.name.binary_name,
            generated_class_loader.bytes.len()
        ),
    );
    let class_loader_class = env
        .define_class(
            Some(class_loader_internal_name),
            &system_loader,
            &generated_class_loader.bytes,
        )
        .context("failed to define generated ClassLoader subclass")?;
    define_loader_step.ok(format!(
        "defined {}",
        generated_class_loader.name.binary_name
    ));

    let register_loader_step = StepTimer::start(
        "generated-class-loader.register",
        format!("binary_name={}", generated_class_loader.name.binary_name),
    );
    register_class_loader_natives(env, &class_loader_class)?;
    register_loader_step.ok("registered generated ClassLoader natives");

    let define_url_connection_step = StepTimer::start(
        "generated-secure-class.define",
        format!(
            "binary_name={}",
            generated_classes.url_connection.name.binary_name
        ),
    );
    let url_connection_class = define_class(
        env,
        &system_loader,
        &generated_classes.url_connection.bytes,
        &generated_classes.url_connection.name.binary_name,
    )
    .context("failed to define generated URLConnection subclass")?;
    define_url_connection_step.ok(format!(
        "defined {}",
        generated_classes.url_connection.name.binary_name
    ));

    let register_url_connection_step = StepTimer::start(
        "generated-secure-class.register",
        format!(
            "binary_name={}",
            generated_classes.url_connection.name.binary_name
        ),
    );
    register_secure_url_connection_natives(env, &url_connection_class)?;
    register_url_connection_step.ok("registered generated URLConnection natives");

    let define_stream_handler_step = StepTimer::start(
        "generated-secure-class.define",
        format!(
            "binary_name={}",
            generated_classes.stream_handler.name.binary_name
        ),
    );
    let stream_handler_class = define_class(
        env,
        &system_loader,
        &generated_classes.stream_handler.bytes,
        &generated_classes.stream_handler.name.binary_name,
    )
    .context("failed to define generated URLStreamHandler subclass")?;
    define_stream_handler_step.ok(format!(
        "defined {}",
        generated_classes.stream_handler.name.binary_name
    ));

    let register_stream_handler_step = StepTimer::start(
        "generated-secure-class.register",
        format!(
            "binary_name={}",
            generated_classes.stream_handler.name.binary_name
        ),
    );
    register_secure_stream_handler_natives(env, &stream_handler_class)?;
    register_stream_handler_step.ok("registered generated URLStreamHandler natives");

    let verify_secure_classes_step = StepTimer::start(
        "generated-secure-class.verify",
        format!(
            "binary_name={}",
            generated_classes.stream_handler.name.binary_name
        ),
    );
    let native_check_results = verify_secure_classes(env, &stream_handler_class)
        .context("failed to verify generated URLStreamHandler/URLConnection natives")?;
    verify_secure_classes_step.ok(format!("native_check_count={}", native_check_results.len()));

    let secure_classes = SecureClassDefinitionResult {
        class_loader_name: resolve_class_name(env, &class_loader_class)
            .context("failed to resolve generated ClassLoader name after DefineClass")?,
        stream_handler_name: resolve_class_name(env, &stream_handler_class)
            .context("failed to resolve generated URLStreamHandler name after DefineClass")?,
        url_connection_name: resolve_class_name(env, &url_connection_class)
            .context("failed to resolve generated URLConnection name after DefineClass")?,
        native_check_results,
    };

    let current_thread_step = StepTimer::start(
        "generated-class-loader.thread-context",
        "attach generated ClassLoader to current thread",
    );
    let current_thread =
        JThread::current_thread(env).context("failed to access current Java thread")?;
    let instantiate_loader_step = StepTimer::start(
        "generated-class-loader.instantiate",
        format!("binary_name={}", secure_classes.class_loader_name),
    );
    let runtime_loader =
        instantiate_generated_class_loader(env, &class_loader_class, &system_loader)?;
    instantiate_loader_step.ok(format!("instantiated {}", secure_classes.class_loader_name));
    current_thread
        .set_context_class_loader(env, &runtime_loader)
        .context("failed to set generated ClassLoader as thread context loader")?;
    current_thread_step.ok(format!(
        "thread context loader set to {}",
        secure_classes.class_loader_name
    ));

    let resolve_main_class_step = StepTimer::start(
        "main-class.resolve",
        format!("main_class={}", manifest.main_class),
    );
    let main_class_name = env
        .new_string(&manifest.main_class)
        .context("failed to allocate Java main class string")?;
    let main_class = JClass::for_name_with_loader(env, main_class_name, true, &runtime_loader)
        .with_context(|| format!("failed to load main class {}", manifest.main_class))?;
    resolve_main_class_step.ok(format!(
        "resolved {} with generated ClassLoader",
        manifest.main_class
    ));
    log_class_loader_details(env, &main_class, "main-class.loader")?;

    let minecraft_main_name = env.new_string("net.minecraft.client.main.Main")?;
    if let Ok(main_runtime_class) =
        JClass::for_name_with_loader(env, minecraft_main_name, false, &runtime_loader)
    {
        log_class_loader_details(env, &main_runtime_class, "minecraft-main.loader")?;
    }

    let invoke_main_class_step = StepTimer::start(
        "main-class.invoke",
        format!(
            "main_class={} argument_count={}",
            manifest.main_class,
            manifest.arguments.len()
        ),
    );
    let arguments = build_java_string_array(env, &manifest.arguments)
        .context("failed to build Java launch arguments array")?;

    match env.call_static_method(
        &main_class,
        jni::jni_str!("main"),
        jni::jni_sig!("([Ljava/lang/String;)V"),
        &[JValue::from(&arguments)],
    ) {
        Ok(_) => {
            invoke_main_class_step.ok(format!("invoked {}.main(String[])", manifest.main_class));
            Ok(secure_classes)
        }
        Err(error) => {
            if matches!(error, JniError::JavaException) && env.exception_check() {
                log_event(
                    "main-class.invoke",
                    format!(
                        "describing pending Java exception for {}",
                        manifest.main_class
                    ),
                );
                env.exception_describe();
            }
            let error = Err(error).with_context(|| {
                format!(
                    "failed to invoke {}.main(String[]) via generated ClassLoader",
                    manifest.main_class
                )
            })?;
            invoke_main_class_step.fail(&error);
            Err(error)
        }
    }
}
