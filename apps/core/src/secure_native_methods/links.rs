use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

use jni::errors::Error;

#[derive(Default)]
struct GeneratedSecureClassLinks {
    url_connection_by_stream_handler: HashMap<String, String>,
}

static GENERATED_SECURE_CLASS_LINKS: OnceLock<Mutex<GeneratedSecureClassLinks>> = OnceLock::new();

fn generated_secure_class_links() -> &'static Mutex<GeneratedSecureClassLinks> {
    GENERATED_SECURE_CLASS_LINKS.get_or_init(|| Mutex::new(GeneratedSecureClassLinks::default()))
}

pub(crate) fn configure_generated_secure_class_links(
    stream_handler_binary_name: &str,
    url_connection_binary_name: &str,
) -> anyhow::Result<()> {
    let mut links = generated_secure_class_links()
        .lock()
        .map_err(|_| anyhow::anyhow!("failed to lock generated secure class link registry"))?;
    links.url_connection_by_stream_handler.insert(
        stream_handler_binary_name.to_owned(),
        url_connection_binary_name.to_owned(),
    );
    Ok(())
}

pub(crate) fn lookup_url_connection_binary_name(
    stream_handler_binary_name: &str,
) -> Result<String, Error> {
    let links = generated_secure_class_links()
        .lock()
        .map_err(|_| Error::TryLock)?;
    links
        .url_connection_by_stream_handler
        .get(stream_handler_binary_name)
        .cloned()
        .ok_or(Error::NullPtr("generated secure class link missing"))
}
