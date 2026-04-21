use rand::{Rng, rng, seq::SliceRandom};

const IDENT_START_CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const IDENT_CONTINUE_CHARS: &[u8] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
const LOWERCASE_CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
const UPPERCASE_CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGIT_CHARS: &[u8] = b"0123456789";

#[derive(Clone, Debug)]
pub struct RandomJavaClassName {
    pub simple_name: String,
    pub binary_name: String,
    pub internal_name: String,
}

impl RandomJavaClassName {
    pub fn source_file_name(&self) -> String {
        format!("{}.java", self.simple_name)
    }

    pub fn package_binary_name(&self) -> &str {
        self.binary_name
            .rsplit_once('.')
            .map(|(package_name, _)| package_name)
            .unwrap_or("")
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RandomJavaNameConfig {
    pub min_package_depth: usize,
    pub max_package_depth: usize,
    pub min_package_segment_len: usize,
    pub max_package_segment_len: usize,
    pub min_simple_name_len: usize,
    pub max_simple_name_len: usize,
}

impl RandomJavaNameConfig {
    pub const fn secure_generated_class() -> Self {
        Self {
            min_package_depth: 10,
            max_package_depth: 18,
            min_package_segment_len: 5,
            max_package_segment_len: 14,
            min_simple_name_len: 14,
            max_simple_name_len: 30,
        }
    }

    pub const fn generated_class_loader() -> Self {
        Self {
            min_package_depth: 11,
            max_package_depth: 20,
            min_package_segment_len: 6,
            max_package_segment_len: 16,
            min_simple_name_len: 18,
            max_simple_name_len: 34,
        }
    }
}

pub fn random_java_class_name(config: RandomJavaNameConfig) -> RandomJavaClassName {
    let mut rng = rng();
    let package_depth = rng.random_range(config.min_package_depth..=config.max_package_depth);
    let package_segments = (0..package_depth)
        .map(|_| {
            random_java_identifier(
                &mut rng,
                config.min_package_segment_len,
                config.max_package_segment_len,
            )
        })
        .collect::<Vec<_>>();
    let simple_name = random_java_identifier(
        &mut rng,
        config.min_simple_name_len,
        config.max_simple_name_len,
    );
    let package_binary_name = package_segments.join(".");
    let package_internal_name = package_segments.join("/");

    RandomJavaClassName {
        binary_name: format!("{package_binary_name}.{simple_name}"),
        internal_name: format!("{package_internal_name}/{simple_name}"),
        simple_name,
    }
}

fn random_java_identifier(rng: &mut impl Rng, min_len: usize, max_len: usize) -> String {
    debug_assert!(
        min_len >= 4,
        "generated Java identifiers need room for mixed character classes"
    );

    let len = rng.random_range(min_len..=max_len);
    let mut chars = Vec::with_capacity(len);
    chars.push(random_char(rng, IDENT_START_CHARS));
    for _ in 1..len {
        chars.push(random_char(rng, IDENT_CONTINUE_CHARS));
    }

    let mut replaceable_positions = (1..len).collect::<Vec<_>>();
    replaceable_positions.shuffle(rng);
    chars[replaceable_positions[0]] = random_char(rng, LOWERCASE_CHARS);
    chars[replaceable_positions[1]] = random_char(rng, UPPERCASE_CHARS);
    chars[replaceable_positions[2]] = random_char(rng, DIGIT_CHARS);

    chars.into_iter().collect()
}

fn random_char(rng: &mut impl Rng, alphabet: &[u8]) -> char {
    let index = rng.random_range(0..alphabet.len());
    alphabet[index] as char
}

#[cfg(test)]
mod tests {
    use super::{RandomJavaClassName, RandomJavaNameConfig, random_java_class_name};

    #[test]
    fn package_binary_name_should_return_empty_when_simple_name_has_no_package() {
        let class_name = RandomJavaClassName {
            simple_name: "Example".to_owned(),
            binary_name: "Example".to_owned(),
            internal_name: "Example".to_owned(),
        };

        assert_eq!(class_name.package_binary_name(), "");
    }

    #[test]
    fn random_java_class_name_should_keep_simple_name_suffixes_in_generated_names() {
        let class_name = random_java_class_name(RandomJavaNameConfig::secure_generated_class());

        assert!(class_name.binary_name.ends_with(&class_name.simple_name));
        assert!(class_name.internal_name.ends_with(&class_name.simple_name));
    }
}
