mod names;
mod stream_handler;
mod url_connection;

use ristretto_classfile::{
    ClassAccessFlags, ClassFile, ConstantPool, Method, attributes::Attribute,
};

use crate::{
    generated_class_support::{BuildClassArtifactSpec, build_class_artifact, method_summaries},
    random_java_name::RandomJavaClassName,
};

pub(crate) type GeneratedClassName = RandomJavaClassName;

pub(crate) struct GeneratedClassArtifact {
    pub(crate) class_file: ClassFile,
    pub(crate) bytes: Vec<u8>,
    pub(crate) name: GeneratedClassName,
}

impl GeneratedClassArtifact {
    pub(crate) fn method_summaries(&self) -> anyhow::Result<Vec<String>> {
        method_summaries(&self.class_file, "generated")
    }
}

pub(crate) struct GeneratedSecureClasses {
    pub(crate) stream_handler: GeneratedClassArtifact,
    pub(crate) url_connection: GeneratedClassArtifact,
}

impl GeneratedSecureClasses {
    pub(crate) fn build() -> anyhow::Result<Self> {
        let names = names::RandomizedSecureClassNames::new();
        Ok(Self {
            stream_handler: stream_handler::build_secure_stream_handler(names.stream_handler)?,
            url_connection: url_connection::build_secure_url_connection(names.url_connection)?,
        })
    }
}

pub(super) fn build_generated_class_artifact(
    name: GeneratedClassName,
    constant_pool: ConstantPool,
    this_class: u16,
    super_class: u16,
    methods: Vec<Method>,
    source_file: Attribute,
) -> anyhow::Result<GeneratedClassArtifact> {
    let (class_file, bytes) = build_class_artifact(BuildClassArtifactSpec {
        name: &name,
        constant_pool,
        access_flags: ClassAccessFlags::PUBLIC | ClassAccessFlags::FINAL | ClassAccessFlags::SUPER,
        this_class,
        super_class,
        methods,
        source_file,
        artifact_label: "generated class",
    })?;

    Ok(GeneratedClassArtifact {
        class_file,
        bytes,
        name,
    })
}
