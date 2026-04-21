use std::ffi::c_void;

use anyhow::Context;
use jni::{Env, NativeMethod, jni_str, objects::JClass};

use super::{
    loading::{find_class_native, load_class_native},
    resources::{
        find_resource_native, find_resources_native, get_resource_native, get_resources_native,
    },
};

const CLASS_LOADER_METHODS: &[NativeMethod] = &[
    unsafe {
        NativeMethod::from_raw_parts(
            jni_str!("loadClass"),
            jni_str!("(Ljava/lang/String;)Ljava/lang/Class;"),
            load_class_native as *mut c_void,
        )
    },
    unsafe {
        NativeMethod::from_raw_parts(
            jni_str!("findClass"),
            jni_str!("(Ljava/lang/String;)Ljava/lang/Class;"),
            find_class_native as *mut c_void,
        )
    },
    unsafe {
        NativeMethod::from_raw_parts(
            jni_str!("findResource"),
            jni_str!("(Ljava/lang/String;)Ljava/net/URL;"),
            find_resource_native as *mut c_void,
        )
    },
    unsafe {
        NativeMethod::from_raw_parts(
            jni_str!("findResources"),
            jni_str!("(Ljava/lang/String;)Ljava/util/Enumeration;"),
            find_resources_native as *mut c_void,
        )
    },
    unsafe {
        NativeMethod::from_raw_parts(
            jni_str!("getResource"),
            jni_str!("(Ljava/lang/String;)Ljava/net/URL;"),
            get_resource_native as *mut c_void,
        )
    },
    unsafe {
        NativeMethod::from_raw_parts(
            jni_str!("getResources"),
            jni_str!("(Ljava/lang/String;)Ljava/util/Enumeration;"),
            get_resources_native as *mut c_void,
        )
    },
];

pub(crate) fn register_class_loader_natives(
    env: &mut Env<'_>,
    class: &JClass<'_>,
) -> anyhow::Result<()> {
    unsafe {
        env.register_native_methods(class, CLASS_LOADER_METHODS)
            .context("failed to register generated ClassLoader natives")?;
    }
    Ok(())
}
