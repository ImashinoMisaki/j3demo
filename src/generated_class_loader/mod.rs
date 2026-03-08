mod builder;

use ristretto_classfile::ClassFile;

use crate::{
    generated_class_support::method_summaries,
    random_java_name::{RandomJavaClassName, RandomJavaNameConfig, random_java_class_name},
};

pub(crate) type GeneratedClassLoaderName = RandomJavaClassName;

pub(crate) struct GeneratedClassLoaderArtifact {
    pub(crate) class_file: ClassFile,
    pub(crate) bytes: Vec<u8>,
    pub(crate) name: GeneratedClassLoaderName,
}

impl GeneratedClassLoaderArtifact {
    pub(crate) fn build() -> anyhow::Result<Self> {
        let name = random_java_class_name(RandomJavaNameConfig::generated_class_loader());
        builder::build_generated_class_loader(name)
    }

    pub(crate) fn method_summaries(&self) -> anyhow::Result<Vec<String>> {
        method_summaries(&self.class_file, "generated ClassLoader")
    }
}
