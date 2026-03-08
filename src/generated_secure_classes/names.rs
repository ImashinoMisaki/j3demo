use crate::random_java_name::{RandomJavaNameConfig, random_java_class_name};

use super::GeneratedClassName;

pub(super) struct RandomizedSecureClassNames {
    pub(super) stream_handler: GeneratedClassName,
    pub(super) url_connection: GeneratedClassName,
}

impl RandomizedSecureClassNames {
    pub(super) fn new() -> Self {
        let stream_handler = random_java_class_name(RandomJavaNameConfig::secure_generated_class());
        let mut url_connection =
            random_java_class_name(RandomJavaNameConfig::secure_generated_class());

        while stream_handler.package_binary_name() == url_connection.package_binary_name() {
            url_connection = random_java_class_name(RandomJavaNameConfig::secure_generated_class());
        }

        Self {
            stream_handler,
            url_connection,
        }
    }
}
