use std::{
    env::join_paths,
    path::PathBuf,
};

use anyhow::{Context, Result, bail};
use jni::{Env, InitArgsBuilder, JNIVersion, JavaVM};

pub struct CreatedVm {
    jvm: JavaVM,
}

impl CreatedVm {
    pub fn jvm(&self) -> &JavaVM {
        &self.jvm
    }

    pub fn with_env<T, F>(&self, callback: F) -> Result<T>
    where
        F: FnOnce(&mut Env) -> Result<T>,
    {
        self.jvm.attach_current_thread(callback)
    }

    pub unsafe fn destroy(self) -> Result<()> {
        unsafe { self.jvm.destroy() }.context("failed to destroy launched Java VM")
    }
}

pub fn create_vm() -> Result<CreatedVm> {
    create_vm_with_options(&VmLaunchOptions::default())
}

#[derive(Debug, Clone, Default)]
pub struct VmLaunchOptions {
    pub class_path_entries: Vec<PathBuf>,
    pub native_library_dirs: Vec<PathBuf>,
}

pub fn create_vm_with_options(options: &VmLaunchOptions) -> Result<CreatedVm> {
    let jvm_dll = bundled_jvm_dll()?;
    let class_path = build_class_path(&options.class_path_entries)?;

    let mut jvm_args = InitArgsBuilder::new()
        .version(JNIVersion::V21)
        .option("-Xcheck:jni")
        .option(format!("-Djava.class.path={class_path}"));

    if !options.native_library_dirs.is_empty() {
        let native_library_path = build_joined_path(&options.native_library_dirs)?;
        jvm_args = jvm_args
            .option(format!("-Djava.library.path={native_library_path}"))
            .option(format!("-Djna.library.path={native_library_path}"));

        if let Some(primary_native_dir) = options.native_library_dirs.first() {
            jvm_args =
                jvm_args.option(format!("-Dorg.lwjgl.librarypath={}", primary_native_dir.display()));
        }
    }

    let jvm_args = jvm_args
        .build()
        .context("failed to build JVM init args")?;

    let jvm = JavaVM::with_libjvm(jvm_args, || Ok(jvm_dll.clone()))
        .with_context(|| format!("failed to load JVM from {}", jvm_dll.display()))?;

    Ok(CreatedVm { jvm })
}

pub fn bundled_jvm_dll() -> Result<PathBuf> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("jdk-21.0.10+7-jre")
        .join("bin")
        .join("server")
        .join("jvm.dll");

    if !path.is_file() {
        bail!("bundled jvm.dll not found: {}", path.display());
    }

    Ok(path)
}

fn build_class_path(entries: &[PathBuf]) -> Result<String> {
    if entries.is_empty() {
        return build_isolated_empty_class_path();
    }

    build_joined_path(entries)
}

fn build_isolated_empty_class_path() -> Result<String> {
    let placeholder = std::env::temp_dir().join(format!(
        "jvmsense3-empty-classpath-{}",
        std::process::id()
    ));
    Ok(placeholder.display().to_string())
}

fn build_joined_path(entries: &[PathBuf]) -> Result<String> {
    let joined = join_paths(entries.iter().map(PathBuf::as_path))
        .context("failed to build platform classpath/native library path")?;
    Ok(joined.to_string_lossy().into_owned())
}
