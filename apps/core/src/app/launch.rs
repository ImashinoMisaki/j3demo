use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};

use super::{
    launch_runtime::launch_main_class,
    types::{LaunchManifest, LaunchResult, manifest_summary},
    validation::{set_launch_current_directory, validate_launch_manifest},
};
use crate::{
    class_loader_native_methods::InstalledClassRegistry,
    generated_class_loader::GeneratedClassLoaderArtifact,
    generated_secure_classes::GeneratedSecureClasses,
    jvm::{VmLaunchOptions, create_vm_with_options},
    launch_logging::StepTimer,
};

pub fn launch_from_manifest_path(path: &Path) -> Result<LaunchResult> {
    let manifest_load_step = StepTimer::start(
        "manifest.load",
        format!(
            "path={} cwd={}",
            path.display(),
            std::env::current_dir()
                .map(|value| value.display().to_string())
                .unwrap_or_else(|_| "<unknown>".to_owned())
        ),
    );
    let manifest_json = match fs::read_to_string(path)
        .with_context(|| format!("failed to read launch manifest {}", path.display()))
    {
        Ok(value) => value,
        Err(error) => {
            manifest_load_step.fail(&error);
            return Err(error);
        }
    };
    let manifest: LaunchManifest = match serde_json::from_str(&manifest_json)
        .with_context(|| format!("failed to parse launch manifest {}", path.display()))
    {
        Ok(value) => value,
        Err(error) => {
            manifest_load_step.fail(&error);
            return Err(error);
        }
    };
    manifest_load_step.ok(format!(
        "bytes={} {}",
        manifest_json.len(),
        manifest_summary(&manifest)
    ));
    launch_application(&manifest)
}

pub fn launch_application(manifest: &LaunchManifest) -> Result<LaunchResult> {
    let launch_step = StepTimer::start("launch.run", manifest_summary(manifest));
    let result = launch_application_inner(manifest);

    match result {
        Ok(result) => {
            launch_step.ok(format!(
                "application_id={} main_class={} native_library_count={}",
                result.application_id, result.main_class, result.native_library_count
            ));
            Ok(result)
        }
        Err(error) => {
            launch_step.fail(&error);
            Err(error)
        }
    }
}

fn launch_application_inner(manifest: &LaunchManifest) -> Result<LaunchResult> {
    let validation_step = StepTimer::start("manifest.validate", manifest_summary(manifest));
    validate_launch_manifest(manifest)?;
    validation_step.ok(format!(
        "entry_exists={} classpath_count={} native_count={}",
        manifest.entry_jar_path.display(),
        manifest.classpath_jar_paths.len(),
        manifest.native_library_count()
    ));

    if let Some(working_directory) = manifest.working_directory.as_deref() {
        let current_directory_step = StepTimer::start(
            "working-directory.set",
            format!("requested={}", working_directory.display()),
        );
        let previous_directory = std::env::current_dir().ok();
        set_launch_current_directory(working_directory)?;
        current_directory_step.ok(format!(
            "previous={} current={}",
            previous_directory
                .as_deref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "<unknown>".to_owned()),
            std::env::current_dir()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|_| "<unknown>".to_owned())
        ));
    }

    let generated_loader_step = StepTimer::start(
        "generated-class-loader.build",
        format!(
            "application_id={} main_class={}",
            manifest.application_id, manifest.main_class
        ),
    );
    let generated_class_loader = GeneratedClassLoaderArtifact::build()?;
    generated_loader_step.ok(format!(
        "binary_name={} bytes={}",
        generated_class_loader.name.binary_name,
        generated_class_loader.bytes.len()
    ));

    let generated_secure_classes_step = StepTimer::start(
        "generated-secure-classes.build",
        format!("application_id={}", manifest.application_id),
    );
    let generated_classes = GeneratedSecureClasses::build()?;
    generated_secure_classes_step.ok(format!(
        "stream_handler={} url_connection={}",
        generated_classes.stream_handler.name.binary_name,
        generated_classes.url_connection.name.binary_name
    ));

    let class_path_entries = build_launch_class_path(manifest);
    let class_registry_step = StepTimer::start(
        "class-registry.install",
        format!(
            "jar_count={} entry_jar={}",
            class_path_entries.len(),
            manifest.entry_jar_path.display()
        ),
    );
    let _installed_class_registry = InstalledClassRegistry::install(&class_path_entries)
        .context("failed to install in-memory application class registry")?;
    class_registry_step.ok(format!(
        "jar_count={} class_count={} resource_count={}",
        _installed_class_registry.jar_count(),
        _installed_class_registry.class_count(),
        _installed_class_registry.resource_count()
    ));

    let native_library_dirs = build_native_library_dirs(manifest);
    #[cfg(windows)]
    let installed_native_library_registry = {
        let native_registry_step = StepTimer::start(
            "native-registry.install",
            format!("managed_count={}", manifest.native_libraries.len()),
        );
        let registry = crate::windows_native_libraries::InstalledNativeLibraryRegistry::install(
            &manifest.native_libraries,
        )
        .context("failed to install in-memory native library registry")?;
        native_registry_step.ok(format!(
            "managed_count={} preloaded_count={} skipped_incompatible_count={}",
            registry.managed_count(),
            registry.preloaded_count(),
            registry.skipped_incompatible_count()
        ));
        registry
    };

    let jvm_create_step = StepTimer::start(
        "jvm.create",
        format!("native_dir_count={}", native_library_dirs.len()),
    );
    let created = create_vm_with_options(&VmLaunchOptions {
        class_path_entries: Vec::new(),
        native_library_dirs,
    })?;
    jvm_create_step.ok("created JVM with in-memory application classpath");

    #[cfg(windows)]
    {
        let jvm_load_hook_step = StepTimer::start(
            "native-registry.jvm-hooks",
            "install JVM/java.dll native library hooks",
        );
        installed_native_library_registry
            .install_jvm_library_hooks()
            .context("failed to install JVM native library hooks")?;
        jvm_load_hook_step.ok("installed JVM/java.dll native library hooks");
    }

    let main_launch_step = StepTimer::start(
        "main.launch",
        format!(
            "main_class={} argument_count={}",
            manifest.main_class,
            manifest.arguments.len()
        ),
    );
    let secure_classes = match created.with_env(|env| {
        launch_main_class(env, manifest, &generated_class_loader, &generated_classes)
    }) {
        Ok(value) => {
            main_launch_step.ok(format!(
                "main_class={} generated_loader={}",
                manifest.main_class, value.class_loader_name
            ));
            value
        }
        Err(error) => {
            main_launch_step.fail(&error);
            return Err(error);
        }
    };

    let destroy_step = StepTimer::start(
        "jvm.destroy",
        format!("application_id={}", manifest.application_id),
    );
    unsafe {
        created.destroy()?;
    }
    destroy_step.ok("destroyed launched JVM");

    Ok(LaunchResult {
        application_id: manifest.application_id,
        application_name: manifest.application_name.clone(),
        main_class: manifest.main_class.clone(),
        entry_jar_path: manifest.entry_jar_path.display().to_string(),
        classpath_count: manifest.classpath_jar_paths.len(),
        native_library_count: manifest.native_library_count(),
        secure_classes,
    })
}

fn build_launch_class_path(manifest: &LaunchManifest) -> Vec<PathBuf> {
    std::iter::once(manifest.entry_jar_path.clone())
        .chain(manifest.classpath_jar_paths.iter().cloned())
        .collect()
}

fn build_native_library_dirs(manifest: &LaunchManifest) -> Vec<PathBuf> {
    if !manifest.native_libraries.is_empty() {
        return collect_unique_parent_directories(
            manifest
                .native_libraries
                .iter()
                .map(|library| library.virtual_path.as_path()),
        );
    }

    collect_unique_parent_directories(manifest.native_library_paths.iter().map(PathBuf::as_path))
}

fn collect_unique_parent_directories<'a>(paths: impl Iterator<Item = &'a Path>) -> Vec<PathBuf> {
    let mut seen = HashSet::new();

    paths
        .filter_map(Path::parent)
        .filter_map(|parent| {
            let parent = parent.to_path_buf();
            if seen.insert(parent.clone()) {
                Some(parent)
            } else {
                None
            }
        })
        .collect()
}
