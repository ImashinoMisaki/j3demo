#[cfg(not(windows))]
pub struct InstalledNativeLibraryRegistry {
    managed_count: usize,
    preloaded_count: usize,
    skipped_incompatible_count: usize,
}

#[cfg(not(windows))]
impl InstalledNativeLibraryRegistry {
    pub fn install(_libraries: &[crate::app::LaunchNativeLibrary]) -> anyhow::Result<Self> {
        Ok(Self {
            managed_count: 0,
            preloaded_count: 0,
            skipped_incompatible_count: 0,
        })
    }

    pub fn managed_count(&self) -> usize {
        self.managed_count
    }

    pub fn preloaded_count(&self) -> usize {
        self.preloaded_count
    }

    pub fn skipped_incompatible_count(&self) -> usize {
        self.skipped_incompatible_count
    }

    pub fn install_jvm_library_hooks(&self) -> anyhow::Result<()> {
        Ok(())
    }
}

#[cfg(windows)]
mod implementation;

#[cfg(windows)]
pub use implementation::InstalledNativeLibraryRegistry;
