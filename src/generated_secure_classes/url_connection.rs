use ristretto_classfile::{ConstantPool, MethodAccessFlags, attributes::Instruction};

use super::{GeneratedClassArtifact, GeneratedClassName, build_generated_class_artifact};
use crate::generated_class_support::{
    add_attribute_names, code_method, native_method, source_file_attribute,
};

pub(super) fn build_secure_url_connection(
    name: GeneratedClassName,
) -> anyhow::Result<GeneratedClassArtifact> {
    let mut constant_pool = ConstantPool::new();
    let this_class = constant_pool.add_class(&name.internal_name)?;
    let super_class = constant_pool.add_class("java/net/URLConnection")?;
    let attributes = add_attribute_names(&mut constant_pool)?;
    let io_exception = constant_pool.add_class("java/io/IOException")?;
    let super_ctor = constant_pool.add_method_ref(super_class, "<init>", "(Ljava/net/URL;)V")?;

    let methods = vec![
        code_method(
            &mut constant_pool,
            attributes.code,
            "<init>",
            "(Ljava/net/URL;)V",
            MethodAccessFlags::PRIVATE,
            &[
                Instruction::Aload_0,
                Instruction::Aload_1,
                Instruction::Invokespecial(super_ctor),
                Instruction::Return,
            ],
        )?,
        code_method(
            &mut constant_pool,
            attributes.code,
            "connect",
            "()V",
            MethodAccessFlags::PUBLIC,
            &[Instruction::Return],
        )?,
        native_method(
            &mut constant_pool,
            attributes.exceptions,
            "getInputStream",
            "()Ljava/io/InputStream;",
            MethodAccessFlags::PUBLIC,
            &[io_exception],
        )?,
    ];
    let source_file = source_file_attribute(&mut constant_pool, attributes.source_file, &name)?;

    build_generated_class_artifact(
        name,
        constant_pool,
        this_class,
        super_class,
        methods,
        source_file,
    )
}
