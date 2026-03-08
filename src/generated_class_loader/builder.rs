use ristretto_classfile::{
    ClassAccessFlags, ConstantPool, Method, MethodAccessFlags,
    attributes::{Attribute, Instruction},
};

use super::{GeneratedClassLoaderArtifact, GeneratedClassLoaderName};
use crate::generated_class_support::{
    BuildClassArtifactSpec, add_attribute_names, build_class_artifact, code_method, native_method,
    source_file_attribute,
};

pub(super) fn build_generated_class_loader(
    name: GeneratedClassLoaderName,
) -> anyhow::Result<GeneratedClassLoaderArtifact> {
    let mut constant_pool = ConstantPool::new();
    let this_class = constant_pool.add_class(&name.internal_name)?;
    let super_class = constant_pool.add_class("java/lang/ClassLoader")?;
    let attributes = add_attribute_names(&mut constant_pool)?;
    let class_not_found_exception = constant_pool.add_class("java/lang/ClassNotFoundException")?;
    let io_exception = constant_pool.add_class("java/io/IOException")?;
    let super_ctor =
        constant_pool.add_method_ref(super_class, "<init>", "(Ljava/lang/ClassLoader;)V")?;
    let get_system_class_loader = constant_pool.add_method_ref(
        super_class,
        "getSystemClassLoader",
        "()Ljava/lang/ClassLoader;",
    )?;

    let mut default_constructor = code_method(
            &mut constant_pool,
            attributes.code,
            "<init>",
            "()V",
            MethodAccessFlags::PUBLIC,
            &[
                Instruction::Aload_0,
                Instruction::Invokestatic(get_system_class_loader),
                Instruction::Invokespecial(super_ctor),
                Instruction::Return,
            ],
        )?;
    ensure_code_max_stack(&mut default_constructor, 2);

    let mut parent_constructor = code_method(
            &mut constant_pool,
            attributes.code,
            "<init>",
            "(Ljava/lang/ClassLoader;)V",
            MethodAccessFlags::PUBLIC,
            &[
                Instruction::Aload_0,
                Instruction::Aload_1,
                Instruction::Invokespecial(super_ctor),
                Instruction::Return,
            ],
        )?;
    ensure_code_max_stack(&mut parent_constructor, 2);

    let methods = vec![
        default_constructor,
        parent_constructor,
        native_method(
            &mut constant_pool,
            attributes.exceptions,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            MethodAccessFlags::PUBLIC,
            &[class_not_found_exception],
        )?,
        native_method(
            &mut constant_pool,
            attributes.exceptions,
            "findClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            MethodAccessFlags::PROTECTED,
            &[class_not_found_exception],
        )?,
        native_method(
            &mut constant_pool,
            attributes.exceptions,
            "findResource",
            "(Ljava/lang/String;)Ljava/net/URL;",
            MethodAccessFlags::PROTECTED,
            &[],
        )?,
        native_method(
            &mut constant_pool,
            attributes.exceptions,
            "findResources",
            "(Ljava/lang/String;)Ljava/util/Enumeration;",
            MethodAccessFlags::PROTECTED,
            &[io_exception],
        )?,
        native_method(
            &mut constant_pool,
            attributes.exceptions,
            "getResource",
            "(Ljava/lang/String;)Ljava/net/URL;",
            MethodAccessFlags::PUBLIC,
            &[],
        )?,
        native_method(
            &mut constant_pool,
            attributes.exceptions,
            "getResources",
            "(Ljava/lang/String;)Ljava/util/Enumeration;",
            MethodAccessFlags::PUBLIC,
            &[io_exception],
        )?,
    ];

    let source_file = source_file_attribute(&mut constant_pool, attributes.source_file, &name)?;
    let (class_file, bytes) = build_class_artifact(BuildClassArtifactSpec {
        name: &name,
        constant_pool,
        access_flags: ClassAccessFlags::PUBLIC | ClassAccessFlags::FINAL | ClassAccessFlags::SUPER,
        this_class,
        super_class,
        methods,
        source_file,
        artifact_label: "generated ClassLoader class",
    })?;

    Ok(GeneratedClassLoaderArtifact {
        class_file,
        bytes,
        name,
    })
}

fn ensure_code_max_stack(method: &mut Method, min_max_stack: u16) {
    for attribute in &mut method.attributes {
        if let Attribute::Code { max_stack, .. } = attribute {
            *max_stack = (*max_stack).max(min_max_stack);
        }
    }
}
