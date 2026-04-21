use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{BufReader, Read},
    path::{Path, PathBuf},
    sync::{Arc, OnceLock, RwLock},
};

use anyhow::{Context, Result};
use dashmap::DashMap;
use jni::errors::Error;
use sha2::{Digest, Sha256};
use zip::ZipArchive;

type ClassBytes = Arc<[u8]>;
type ResourceBytes = Arc<[u8]>;

#[derive(Clone)]
pub(crate) struct InMemoryResource {
    resource_name: Arc<str>,
    source_jar_path: Arc<PathBuf>,
    directory: bool,
    bytes: ResourceBytes,
}

impl InMemoryResource {
    pub(crate) fn resource_name(&self) -> &str {
        &self.resource_name
    }

    pub(crate) fn source_jar_path(&self) -> &Path {
        self.source_jar_path.as_path()
    }

    pub(crate) fn is_directory(&self) -> bool {
        self.directory
    }

    pub(crate) fn bytes(&self) -> ResourceBytes {
        self.bytes.clone()
    }
}

static IN_MEMORY_CLASS_REGISTRY: OnceLock<RwLock<HashMap<String, ClassBytes>>> = OnceLock::new();
static IN_MEMORY_RESOURCE_REGISTRY: OnceLock<DashMap<String, Vec<Arc<InMemoryResource>>>> =
    OnceLock::new();
static IN_MEMORY_RESOURCE_URL_REGISTRY: OnceLock<DashMap<String, Arc<InMemoryResource>>> =
    OnceLock::new();
static IN_MEMORY_RESOURCE_FILE_REGISTRY: OnceLock<DashMap<String, Arc<InMemoryResource>>> =
    OnceLock::new();

fn in_memory_class_registry() -> &'static RwLock<HashMap<String, ClassBytes>> {
    IN_MEMORY_CLASS_REGISTRY.get_or_init(|| RwLock::new(HashMap::new()))
}

fn in_memory_resource_registry() -> &'static DashMap<String, Vec<Arc<InMemoryResource>>> {
    IN_MEMORY_RESOURCE_REGISTRY.get_or_init(DashMap::new)
}

fn in_memory_resource_url_registry() -> &'static DashMap<String, Arc<InMemoryResource>> {
    IN_MEMORY_RESOURCE_URL_REGISTRY.get_or_init(DashMap::new)
}

fn in_memory_resource_file_registry() -> &'static DashMap<String, Arc<InMemoryResource>> {
    IN_MEMORY_RESOURCE_FILE_REGISTRY.get_or_init(DashMap::new)
}

pub(crate) struct InstalledClassRegistry {
    active: bool,
    jar_count: usize,
    class_count: usize,
    resource_count: usize,
}

impl InstalledClassRegistry {
    pub(crate) fn install(jar_paths: &[PathBuf]) -> Result<Self> {
        let virtual_resource_root = std::env::current_dir()
            .context("failed to resolve current working directory for virtual resource paths")?;
        let mut classes = HashMap::new();
        let mut resources_by_name: HashMap<String, Vec<Arc<InMemoryResource>>> = HashMap::new();
        let mut resources_by_url_path: HashMap<String, Arc<InMemoryResource>> = HashMap::new();
        let mut resources_by_file_path: HashMap<String, Arc<InMemoryResource>> = HashMap::new();
        let mut resource_count = 0usize;

        for jar_path in jar_paths {
            resource_count += load_entries_from_jar(
                jar_path,
                &virtual_resource_root,
                &mut classes,
                &mut resources_by_name,
                &mut resources_by_url_path,
                &mut resources_by_file_path,
            )?;
        }

        let mut class_registry = in_memory_class_registry()
            .write()
            .map_err(|_| anyhow::anyhow!("failed to lock in-memory class registry for install"))?;
        *class_registry = classes;
        drop(class_registry);

        let resource_registry = in_memory_resource_registry();
        resource_registry.clear();
        for (resource_name, entries) in resources_by_name {
            resource_registry.insert(resource_name, entries);
        }

        let resource_url_registry = in_memory_resource_url_registry();
        resource_url_registry.clear();
        for (url_path, resource) in resources_by_url_path {
            resource_url_registry.insert(url_path, resource);
        }

        let resource_file_registry = in_memory_resource_file_registry();
        resource_file_registry.clear();
        for (file_path, resource) in resources_by_file_path {
            resource_file_registry.insert(file_path, resource);
        }

        let class_count = in_memory_class_registry()
            .read()
            .map_err(|_| anyhow::anyhow!("failed to lock in-memory class registry after install"))?
            .len();

        Ok(Self {
            active: true,
            jar_count: jar_paths.len(),
            class_count,
            resource_count,
        })
    }

    pub(crate) fn jar_count(&self) -> usize {
        self.jar_count
    }

    pub(crate) fn class_count(&self) -> usize {
        self.class_count
    }

    pub(crate) fn resource_count(&self) -> usize {
        self.resource_count
    }
}

impl Drop for InstalledClassRegistry {
    fn drop(&mut self) {
        if !self.active {
            return;
        }

        if let Ok(mut registry) = in_memory_class_registry().write() {
            registry.clear();
        }
        in_memory_resource_registry().clear();
        in_memory_resource_url_registry().clear();
        in_memory_resource_file_registry().clear();
        self.active = false;
    }
}

pub(crate) fn lookup_class_bytes(binary_name: &str) -> Result<Option<ClassBytes>, Error> {
    let registry = in_memory_class_registry()
        .read()
        .map_err(|_| Error::TryLock)?;
    Ok(registry.get(binary_name).cloned())
}

pub(crate) fn lookup_resource_entries(
    resource_name: &str,
) -> Result<Vec<Arc<InMemoryResource>>, Error> {
    let normalized = normalize_resource_name(resource_name)
        .ok_or(Error::NullPtr("resource lookup name was empty"))?;
    Ok(in_memory_resource_registry()
        .get(&normalized)
        .map(|entry| entry.value().clone())
        .unwrap_or_default())
}

pub(crate) fn lookup_primary_resource_bytes(
    resource_name: &str,
) -> Result<Option<ResourceBytes>, Error> {
    Ok(lookup_resource_entries(resource_name)?
        .iter()
        .find(|entry| !entry.is_directory())
        .map(|entry| entry.bytes()))
}

pub(crate) fn lookup_resource_bytes_by_url_path(
    url_path: &str,
) -> Result<Option<ResourceBytes>, Error> {
    let normalized = normalize_resource_url_path(url_path)
        .ok_or(Error::NullPtr("resource URL path was empty"))?;
    Ok(in_memory_resource_url_registry()
        .get(&normalized)
        .filter(|entry| !entry.value().is_directory())
        .map(|entry| entry.value().bytes()))
}

pub(crate) fn lookup_resource_bytes_by_virtual_path(
    virtual_path: &str,
) -> Result<Option<ResourceBytes>, Error> {
    let normalized = normalize_virtual_resource_path(virtual_path)
        .ok_or(Error::NullPtr("resource virtual path was empty"))?;
    Ok(in_memory_resource_file_registry()
        .get(&normalized)
        .filter(|entry| !entry.value().is_directory())
        .map(|entry| entry.value().bytes()))
}

fn load_entries_from_jar(
    jar_path: &Path,
    virtual_resource_root: &Path,
    classes: &mut HashMap<String, ClassBytes>,
    resources_by_name: &mut HashMap<String, Vec<Arc<InMemoryResource>>>,
    resources_by_url_path: &mut HashMap<String, Arc<InMemoryResource>>,
    resources_by_file_path: &mut HashMap<String, Arc<InMemoryResource>>,
) -> Result<usize> {
    let source_jar_path = Arc::new(jar_path.to_path_buf());
    let file = File::open(jar_path)
        .with_context(|| format!("failed to open cached jar {}", jar_path.display()))?;
    let mut archive = ZipArchive::new(BufReader::new(file))
        .with_context(|| format!("failed to read jar archive {}", jar_path.display()))?;
    let mut resource_count = 0usize;
    let mut directory_names = HashSet::new();

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).with_context(|| {
            format!(
                "failed to read jar entry #{index} from {}",
                jar_path.display()
            )
        })?;
        if !entry.is_file() {
            continue;
        }

        let entry_name = entry.name().to_owned();
        let mut bytes = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut bytes).with_context(|| {
            format!(
                "failed to read jar entry {} from {}",
                entry_name,
                jar_path.display()
            )
        })?;

        let is_class_entry = if let Some(binary_name) = class_entry_binary_name(&entry_name) {
            classes
                .entry(binary_name)
                .or_insert_with(|| Arc::<[u8]>::from(bytes.clone()));
            true
        } else {
            false
        };

        let Some(resource_name) = normalize_resource_name(&entry_name) else {
            continue;
        };
        collect_parent_directory_resource_names(&resource_name, &mut directory_names);
        let url_path = build_resource_url_path(jar_path, &entry_name);
        let virtual_file_path =
            build_resource_virtual_file_path(virtual_resource_root, &resource_name);
        let normalized_virtual_file_path = normalize_virtual_resource_path(&virtual_file_path)
            .ok_or_else(|| anyhow::anyhow!("virtual resource path unexpectedly empty"))?;
        let resource = Arc::new(InMemoryResource {
            resource_name: Arc::<str>::from(resource_name.as_str()),
            source_jar_path: source_jar_path.clone(),
            directory: false,
            bytes: Arc::<[u8]>::from(bytes),
        });

        resources_by_name
            .entry(resource_name)
            .or_default()
            .push(resource.clone());
        resources_by_url_path.insert(url_path, resource.clone());
        resources_by_file_path
            .entry(normalized_virtual_file_path)
            .or_insert_with(|| resource.clone());
        if !is_class_entry {
            resource_count += 1;
        }
    }

    for directory_name in directory_names {
        let resource = Arc::new(InMemoryResource {
            resource_name: Arc::<str>::from(directory_name.as_str()),
            source_jar_path: source_jar_path.clone(),
            directory: true,
            bytes: Arc::<[u8]>::from([]),
        });
        resources_by_name
            .entry(directory_name)
            .or_default()
            .push(resource);
    }

    Ok(resource_count)
}

fn collect_parent_directory_resource_names(resource_name: &str, target: &mut HashSet<String>) {
    let mut remainder = resource_name;
    while let Some((parent, _)) = remainder.rsplit_once('/') {
        if parent.is_empty() {
            break;
        }
        if !target.insert(parent.to_owned()) {
            break;
        }
        remainder = parent;
    }
}

fn class_entry_binary_name(entry_name: &str) -> Option<String> {
    if !entry_name.ends_with(".class") {
        return None;
    }
    if entry_name.starts_with("META-INF/") {
        return None;
    }

    let class_name = entry_name.strip_suffix(".class")?;
    if class_name.is_empty() {
        return None;
    }

    Some(class_name.replace('/', "."))
}

fn normalize_resource_name(entry_name: &str) -> Option<String> {
    let normalized = entry_name.replace('\\', "/");
    let normalized = normalized.trim_start_matches('/');
    if normalized.is_empty() {
        None
    } else {
        Some(normalized.to_owned())
    }
}

fn normalize_resource_url_path(url_path: &str) -> Option<String> {
    let normalized = url_path.replace('\\', "/");
    let normalized = normalized.trim();
    if normalized.is_empty() {
        return None;
    }

    if normalized.starts_with('/') {
        Some(normalized.to_owned())
    } else {
        Some(format!("/{normalized}"))
    }
}

fn build_resource_url_path(jar_path: &Path, entry_name: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(jar_path.to_string_lossy().as_bytes());
    hasher.update([0]);
    hasher.update(entry_name.as_bytes());
    format!("/resource/{}", bytes_to_hex(&hasher.finalize()))
}

fn build_resource_virtual_file_path(virtual_resource_root: &Path, resource_name: &str) -> String {
    virtual_resource_root
        .join(resource_name)
        .display()
        .to_string()
}

fn normalize_virtual_resource_path(virtual_path: &str) -> Option<String> {
    let normalized = virtual_path.replace('\\', "/");
    let normalized = normalized.trim();
    if normalized.is_empty() {
        return None;
    }

    #[cfg(windows)]
    {
        Some(normalized.to_ascii_lowercase())
    }

    #[cfg(not(windows))]
    {
        Some(normalized.to_owned())
    }
}

fn bytes_to_hex(bytes: &[u8]) -> String {
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    hex
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        io::Write,
        path::Path,
        sync::{Mutex, OnceLock},
        time::{SystemTime, UNIX_EPOCH},
    };

    use anyhow::Result;
    use zip::{ZipWriter, write::SimpleFileOptions};

    use super::{
        InstalledClassRegistry, lookup_primary_resource_bytes,
        lookup_resource_bytes_by_virtual_path, lookup_resource_entries,
    };

    fn test_guard() -> &'static Mutex<()> {
        static GUARD: OnceLock<Mutex<()>> = OnceLock::new();
        GUARD.get_or_init(|| Mutex::new(()))
    }

    #[test]
    fn install_should_index_non_class_resources_in_classpath_order() -> Result<()> {
        let _guard = test_guard()
            .lock()
            .map_err(|_| anyhow::anyhow!("failed to lock resource registry test guard"))?;
        let temp_dir = std::env::temp_dir().join(format!(
            "jvmsense3-resource-registry-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|error| anyhow::anyhow!("system time before UNIX_EPOCH: {error}"))?
                .as_nanos()
        ));
        fs::create_dir_all(&temp_dir)?;

        let first_jar = temp_dir.join("first.jar");
        let second_jar = temp_dir.join("second.jar");
        create_test_jar(
            &first_jar,
            &[
                ("assets/example.txt", b"first-resource".as_slice()),
                ("sample/App.class", &[0xCA, 0xFE, 0xBA, 0xBE]),
            ],
        )?;
        create_test_jar(
            &second_jar,
            &[("assets/example.txt", b"second-resource".as_slice())],
        )?;

        let installed = InstalledClassRegistry::install(&[first_jar, second_jar])?;
        assert_eq!(installed.jar_count(), 2);
        assert_eq!(installed.class_count(), 1);
        assert_eq!(installed.resource_count(), 2);

        let entries = lookup_resource_entries("assets/example.txt")?;
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].bytes().as_ref(), b"first-resource");
        assert_eq!(entries[1].bytes().as_ref(), b"second-resource");

        let first_virtual_path = std::env::current_dir()?
            .join("assets")
            .join("example.txt")
            .display()
            .to_string();
        let second_virtual_path = first_virtual_path.clone();
        assert_eq!(first_virtual_path, second_virtual_path);
        assert_eq!(
            lookup_resource_bytes_by_virtual_path(&first_virtual_path)?
                .ok_or_else(|| anyhow::anyhow!("missing first resource bytes"))?
                .as_ref(),
            b"first-resource"
        );
        assert_eq!(
            lookup_resource_bytes_by_virtual_path(&second_virtual_path)?
                .ok_or_else(|| anyhow::anyhow!("missing second resource bytes"))?
                .as_ref(),
            b"first-resource"
        );

        drop(installed);
        fs::remove_dir_all(&temp_dir)?;
        Ok(())
    }

    #[test]
    fn install_should_index_parent_directories_as_virtual_entries() -> Result<()> {
        let _guard = test_guard()
            .lock()
            .map_err(|_| anyhow::anyhow!("failed to lock resource registry test guard"))?;
        let temp_dir = std::env::temp_dir().join(format!(
            "jvmsense3-resource-directory-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|error| anyhow::anyhow!("system time before UNIX_EPOCH: {error}"))?
                .as_nanos()
        ));
        fs::create_dir_all(&temp_dir)?;

        let jar_path = temp_dir.join("resources.jar");
        create_test_jar(
            &jar_path,
            &[("assets/minecraft/advancements/story/root.json", b"{}")],
        )?;

        let installed = InstalledClassRegistry::install(std::slice::from_ref(&jar_path))?;
        assert_eq!(installed.resource_count(), 1);

        let directory_entries = lookup_resource_entries("assets/minecraft/advancements")?;
        assert_eq!(directory_entries.len(), 1);
        assert!(directory_entries[0].is_directory());
        assert_eq!(
            lookup_primary_resource_bytes("assets/minecraft/advancements")?,
            None
        );

        let file_entries =
            lookup_resource_entries("assets/minecraft/advancements/story/root.json")?;
        assert_eq!(file_entries.len(), 1);
        assert!(!file_entries[0].is_directory());

        drop(installed);
        fs::remove_dir_all(&temp_dir)?;
        Ok(())
    }

    fn create_test_jar(path: &Path, entries: &[(&str, &[u8])]) -> Result<()> {
        let file = fs::File::create(path)?;
        let mut writer = ZipWriter::new(file);
        let options = SimpleFileOptions::default();

        for (entry_name, bytes) in entries {
            writer.start_file(entry_name, options)?;
            writer.write_all(bytes)?;
        }

        writer.finish()?;
        Ok(())
    }
}
