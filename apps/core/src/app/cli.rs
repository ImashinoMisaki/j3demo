use std::{ffi::OsString, path::PathBuf};

use anyhow::{Context, Result, bail};

use super::{
    launch::launch_from_manifest_path,
    runtime_report::generate_runtime_report,
    types::{LaunchResult, RuntimeReport},
};

pub fn run_cli() -> Result<()> {
    let mut args = std::env::args_os();
    let _program = args.next();

    match args.next() {
        None => {
            let report = generate_runtime_report()?;
            print_runtime_report(&report);
            Ok(())
        }
        Some(command) if command.to_string_lossy() == "launch" => {
            let manifest_path = parse_launch_manifest_path(args)?;
            let result = launch_from_manifest_path(&manifest_path)?;
            print_launch_result(&result);
            Ok(())
        }
        Some(command) => bail!("unsupported command: {}", command.to_string_lossy()),
    }
}

fn parse_launch_manifest_path(mut args: impl Iterator<Item = OsString>) -> Result<PathBuf> {
    let mut manifest_path: Option<PathBuf> = None;

    while let Some(argument) = args.next() {
        match argument.to_string_lossy().as_ref() {
            "--manifest" => {
                let value = args
                    .next()
                    .context("launch requires a value after --manifest")?;
                if manifest_path.is_some() {
                    bail!("launch accepts exactly one --manifest argument");
                }
                manifest_path = Some(PathBuf::from(value));
            }
            other => bail!("unsupported launch argument: {other}"),
        }
    }

    manifest_path.context("launch requires --manifest <path>")
}

fn print_runtime_report(report: &RuntimeReport) {
    println!("JVM started from: {}", report.jvm_path);
    println!("JavaVM pointer: {}", report.java_vm_pointer);
    println!("JNIEnv pointer: {}", report.jni_env_pointer);
    println!(
        "JNIEnv acquired successfully, JNI version: {}",
        report.jni_version
    );
    println!("Generated classes:");
    for generated_class in &report.generated_classes {
        println!(
            "  - {} ({}), bytes={}",
            generated_class.internal_name, generated_class.binary_name, generated_class.byte_len
        );
    }
    if let Some(class_loader) = report.generated_classes.first() {
        println!("Generated ClassLoader methods:");
        for method in &class_loader.methods {
            println!("  - {method}");
        }
    }
    if let Some(stream_handler) = report.generated_classes.get(1) {
        println!("Generated URLStreamHandler methods:");
        for method in &stream_handler.methods {
            println!("  - {method}");
        }
    }
    if let Some(url_connection) = report.generated_classes.get(2) {
        println!("Generated URLConnection methods:");
        for method in &url_connection.methods {
            println!("  - {method}");
        }
    }
    println!(
        "Defined ClassLoader class as: {}",
        report.secure_classes.class_loader_name
    );
    println!(
        "Defined stream handler class as: {}",
        report.secure_classes.stream_handler_name
    );
    println!(
        "Defined URL connection class as: {}",
        report.secure_classes.url_connection_name
    );
    println!("Registered native checks:");
    for result in &report.secure_classes.native_check_results {
        println!("  - {result}");
    }
}

fn print_launch_result(result: &LaunchResult) {
    println!(
        "Launched application #{} {}",
        result.application_id, result.application_name
    );
    println!("Main-Class: {}", result.main_class);
    println!("Entry JAR: {}", result.entry_jar_path);
    println!("Classpath JARs: {}", result.classpath_count);
    println!("Native libraries: {}", result.native_library_count);
    println!(
        "Injected generated loader: {}",
        result.secure_classes.class_loader_name
    );
}
