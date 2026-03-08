use anyhow::Context;
use ristretto_classfile::{
    ClassAccessFlags, ClassFile, ConstantPool, JAVA_6, Method, MethodAccessFlags,
    attributes::{Attribute, Instruction, MaxLocals, MaxStack},
};

use crate::random_java_name::RandomJavaClassName;

pub(crate) struct AttributeNames {
    pub(crate) code: u16,
    pub(crate) exceptions: u16,
    pub(crate) source_file: u16,
}

pub(crate) struct BuildClassArtifactSpec<'a> {
    pub(crate) name: &'a RandomJavaClassName,
    pub(crate) constant_pool: ConstantPool,
    pub(crate) access_flags: ClassAccessFlags,
    pub(crate) this_class: u16,
    pub(crate) super_class: u16,
    pub(crate) methods: Vec<Method>,
    pub(crate) source_file: Attribute,
    pub(crate) artifact_label: &'a str,
}

pub(crate) fn add_attribute_names(
    constant_pool: &mut ConstantPool,
) -> anyhow::Result<AttributeNames> {
    Ok(AttributeNames {
        code: constant_pool.add_utf8("Code")?,
        exceptions: constant_pool.add_utf8("Exceptions")?,
        source_file: constant_pool.add_utf8("SourceFile")?,
    })
}

pub(crate) fn source_file_attribute(
    constant_pool: &mut ConstantPool,
    source_file_name_index: u16,
    class_name: &RandomJavaClassName,
) -> anyhow::Result<Attribute> {
    Ok(Attribute::SourceFile {
        name_index: source_file_name_index,
        source_file_index: constant_pool.add_utf8(class_name.source_file_name())?,
    })
}

pub(crate) fn build_class_artifact(
    spec: BuildClassArtifactSpec<'_>,
) -> anyhow::Result<(ClassFile, Vec<u8>)> {
    let BuildClassArtifactSpec {
        name,
        constant_pool,
        access_flags,
        this_class,
        super_class,
        methods,
        source_file,
        artifact_label,
    } = spec;
    let class_file = ClassFile {
        version: JAVA_6,
        constant_pool,
        access_flags,
        this_class,
        super_class,
        methods,
        attributes: vec![source_file],
        ..Default::default()
    };
    class_file.verify().with_context(|| {
        format!(
            "{artifact_label} {} did not pass verification",
            name.internal_name
        )
    })?;

    let mut bytes = Vec::new();
    class_file.to_bytes(&mut bytes).with_context(|| {
        format!(
            "failed to serialize {artifact_label} {}",
            name.internal_name
        )
    })?;

    Ok((class_file, bytes))
}

pub(crate) fn method_summaries(
    class_file: &ClassFile,
    artifact_label: &str,
) -> anyhow::Result<Vec<String>> {
    class_file
        .methods
        .iter()
        .map(|method| {
            let name = class_file
                .constant_pool
                .try_get_utf8(method.name_index)
                .with_context(|| format!("failed to resolve {artifact_label} method name"))?;
            let descriptor = class_file
                .constant_pool
                .try_get_utf8(method.descriptor_index)
                .with_context(|| format!("failed to resolve {artifact_label} method descriptor"))?;
            Ok(format!(
                "{} {}{}",
                method.access_flags.as_code(),
                name,
                descriptor
            ))
        })
        .collect()
}

pub(crate) fn code_method(
    constant_pool: &mut ConstantPool,
    code_attribute_name: u16,
    name: &str,
    descriptor: &str,
    access_flags: MethodAccessFlags,
    instructions: &[Instruction],
) -> anyhow::Result<Method> {
    let name_index = constant_pool.add_utf8(name)?;
    let descriptor_index = constant_pool.add_utf8(descriptor)?;
    let mut method = Method {
        access_flags,
        name_index,
        descriptor_index,
        attributes: Vec::new(),
    };
    let code = instructions.to_vec();
    let max_stack = code.max_stack(constant_pool)?;
    let max_locals = code.max_locals(constant_pool, &method)?;
    method.attributes.push(Attribute::Code {
        name_index: code_attribute_name,
        max_stack,
        max_locals,
        code,
        exception_table: Vec::new(),
        attributes: Vec::new(),
    });
    Ok(method)
}

pub(crate) fn native_method(
    constant_pool: &mut ConstantPool,
    exceptions_attribute_name: u16,
    name: &str,
    descriptor: &str,
    access_flags: MethodAccessFlags,
    exception_indexes: &[u16],
) -> anyhow::Result<Method> {
    let name_index = constant_pool.add_utf8(name)?;
    let descriptor_index = constant_pool.add_utf8(descriptor)?;
    let mut attributes = Vec::new();

    if !exception_indexes.is_empty() {
        attributes.push(Attribute::Exceptions {
            name_index: exceptions_attribute_name,
            exception_indexes: exception_indexes.to_vec(),
        });
    }

    Ok(Method {
        access_flags: access_flags | MethodAccessFlags::NATIVE,
        name_index,
        descriptor_index,
        attributes,
    })
}
