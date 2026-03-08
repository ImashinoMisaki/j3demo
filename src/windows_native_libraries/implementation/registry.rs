use super::*;

impl NativeLibraryRegistry {
    pub(super) fn new(libraries: &[LaunchNativeLibrary]) -> Result<Self> {
        let mut entries = Vec::with_capacity(libraries.len());
        let mut by_virtual_path = HashMap::with_capacity(libraries.len());
        let mut by_file_name = HashMap::with_capacity(libraries.len());

        for library in libraries {
            let normalized_virtual_path = normalize_windows_path(&library.virtual_path);
            let normalized_file_name = normalize_file_name(&library.file_name);

            if normalized_file_name.is_empty() {
                bail!("native library file_name must not be empty");
            }
            if by_virtual_path
                .insert(normalized_virtual_path.clone(), entries.len())
                .is_some()
            {
                bail!(
                    "duplicate virtual native library path: {}",
                    library.virtual_path.display()
                );
            }
            if by_file_name
                .insert(normalized_file_name.clone(), entries.len())
                .is_some()
            {
                bail!(
                    "duplicate native library filename in launch manifest: {}",
                    library.file_name
                );
            }

            entries.push(NativeLibraryEntry {
                file_name: library.file_name.clone(),
                payload_path: library.payload_path.clone(),
                storage_encoding: library.storage_encoding.clone(),
                sha256: library.sha256.clone(),
                size_bytes: library.size_bytes,
                state: Mutex::new(NativeLibraryState::NotLoaded),
                jni_version: Mutex::new(None),
                exported_symbols: Mutex::new(HashMap::new()),
            });
        }

        Ok(Self {
            entries,
            by_virtual_path,
            by_file_name,
            handle_to_index: Mutex::new(HashMap::new()),
        })
    }

    pub(super) fn preload_all(&self) -> Result<()> {
        for index in 0..self.entries.len() {
            let entry = &self.entries[index];
            let preload_step = StepTimer::start(
                "native-registry.preload",
                format!(
                    "file={} payload={}",
                    entry.file_name,
                    entry.payload_path.display()
                ),
            );
            match self.load_by_index(index) {
                Ok(handle) => {
                    preload_step.ok(format!(
                        "file={} handle=0x{:x}",
                        entry.file_name, handle as usize
                    ));
                }
                Err(error) if self.is_incompatible(index) => {
                    preload_step.skip(format_error_chain(&error));
                }
                Err(error) => {
                    preload_step.fail(&error);
                    return Err(error);
                }
            }
        }
        Ok(())
    }

    pub(super) fn install_summary(&self) -> NativeRegistryInstallSummary {
        let mut summary = NativeRegistryInstallSummary {
            managed_count: self.entries.len(),
            preloaded_count: 0,
            skipped_incompatible_count: 0,
        };

        for entry in &self.entries {
            match *entry
                .state
                .lock()
                .expect("native library registry poisoned")
            {
                NativeLibraryState::Loaded(_) => {
                    summary.preloaded_count += 1;
                }
                NativeLibraryState::Incompatible(_) => {
                    summary.skipped_incompatible_count += 1;
                }
                NativeLibraryState::NotLoaded | NativeLibraryState::Loading => {}
            }
        }

        summary
    }

    pub(super) fn load_by_request(&self, request: &str) -> Result<Option<HMODULE>> {
        let Some(index) = self.lookup_index(request) else {
            return Ok(None);
        };

        self.load_by_index(index)
            .map(|handle| handle as HMODULE)
            .map(Some)
    }

    fn lookup_index(&self, request: &str) -> Option<usize> {
        let normalized_request = normalize_request_string(request);
        self.by_virtual_path
            .get(&normalized_request)
            .copied()
            .or_else(|| {
                extract_file_name(request)
                    .map(|file_name| normalize_file_name(&file_name))
                    .and_then(|file_name| self.by_file_name.get(&file_name).copied())
            })
    }

    pub(super) fn file_size_from_request(&self, request: &str) -> Option<u64> {
        self.lookup_index(request)
            .map(|index| self.entries[index].size_bytes)
    }

    pub(super) fn is_managed_handle(&self, module: HMODULE) -> bool {
        self.handle_to_index
            .lock()
            .expect("native library registry poisoned")
            .contains_key(&(module as usize))
    }

    pub(super) fn resolve_symbol_for_handle(
        &self,
        module: HMODULE,
        symbol_name: &str,
    ) -> Option<ResolvedNativeSymbol> {
        let index = self.lookup_index_by_handle(module)?;
        self.lookup_symbol_for_index(index, symbol_name)
            .map(|address| ResolvedNativeSymbol {
                index,
                address,
                symbol_name: symbol_name.to_owned(),
            })
    }

    pub(super) fn get_proc_address(&self, module: HMODULE, name: *const u8) -> Option<FARPROC> {
        if !self.is_managed_handle(module) {
            return None;
        }

        if !is_ordinal_ptr(name) {
            let symbol_name = ansi_ptr_to_string_lossy(name);
            if let Some(resolved) = self.resolve_symbol_for_handle(module, &symbol_name) {
                return Some(farproc_from_ptr(resolved.address as *mut std_c_void));
            }
        }

        Some(farproc_from_memory_module(unsafe {
            MemoryGetProcAddress(module as HMEMORYMODULE, name.cast())
        }))
    }

    pub(super) fn load_by_index(&self, index: usize) -> Result<HMEMORYMODULE> {
        {
            let state = self.entries[index]
                .state
                .lock()
                .expect("native library registry poisoned");
            match *state {
                NativeLibraryState::Loaded(handle) => return Ok(handle as HMEMORYMODULE),
                NativeLibraryState::Loading => bail!(
                    "circular native dependency while loading {}",
                    self.entries[index].file_name
                ),
                NativeLibraryState::Incompatible(machine) => {
                    return Err(incompatible_machine_error(&self.entries[index], machine));
                }
                NativeLibraryState::NotLoaded => {}
            }
        }

        {
            let mut state = self.entries[index]
                .state
                .lock()
                .expect("native library registry poisoned");
            match *state {
                NativeLibraryState::Loaded(handle) => return Ok(handle as HMEMORYMODULE),
                NativeLibraryState::Loading => bail!(
                    "circular native dependency while loading {}",
                    self.entries[index].file_name
                ),
                NativeLibraryState::Incompatible(machine) => {
                    return Err(incompatible_machine_error(&self.entries[index], machine));
                }
                NativeLibraryState::NotLoaded => {
                    *state = NativeLibraryState::Loading;
                }
            }
        }

        let result = self.load_by_index_inner(index);
        match result {
            Ok(handle) => {
                *self.entries[index]
                    .state
                    .lock()
                    .expect("native library registry poisoned") =
                    NativeLibraryState::Loaded(handle as usize);
                self.handle_to_index
                    .lock()
                    .expect("native library registry poisoned")
                    .insert(handle as usize, index);
                Ok(handle)
            }
            Err(NativeLibraryLoadFailure::IncompatibleMachine { machine }) => {
                *self.entries[index]
                    .state
                    .lock()
                    .expect("native library registry poisoned") =
                    NativeLibraryState::Incompatible(machine);
                Err(incompatible_machine_error(&self.entries[index], machine))
            }
            Err(NativeLibraryLoadFailure::Other(error)) => {
                *self.entries[index]
                    .state
                    .lock()
                    .expect("native library registry poisoned") = NativeLibraryState::NotLoaded;
                Err(error)
            }
        }
    }

    pub(super) fn is_incompatible(&self, index: usize) -> bool {
        matches!(
            *self.entries[index]
                .state
                .lock()
                .expect("native library registry poisoned"),
            NativeLibraryState::Incompatible(_)
        )
    }

    fn load_by_index_inner(
        &self,
        index: usize,
    ) -> std::result::Result<HMEMORYMODULE, NativeLibraryLoadFailure> {
        let entry = &self.entries[index];
        let payload_bytes = fs::read(&entry.payload_path).with_context(|| {
            format!(
                "failed to read cached native payload {}",
                entry.payload_path.display()
            )
        })?;
        let raw_bytes = decode_native_payload(entry, &payload_bytes)?;
        let machine = detect_pe_machine(&raw_bytes).with_context(|| {
            format!(
                "failed to inspect PE headers for {} from {}",
                entry.file_name,
                entry.payload_path.display()
            )
        })?;
        if !machine.is_compatible_with_current_process() {
            return Err(NativeLibraryLoadFailure::IncompatibleMachine { machine });
        }

        let module = unsafe {
            MemoryLoadLibraryEx(
                raw_bytes.as_ptr().cast(),
                raw_bytes.len(),
                default_alloc,
                default_free,
                custom_load_library,
                custom_get_proc_address_raw,
                custom_free_library,
                self as *const Self as *mut std_c_void,
            )
        };

        if module.is_null() {
            let win32_error = unsafe { GetLastError() };
            return Err(NativeLibraryLoadFailure::Other(anyhow!(
                    "failed to memory-load native library {} from {} (pe_machine={}, process_machine={}, win32_error={} {})",
                    entry.file_name,
                    entry.payload_path.display(),
                    machine,
                    PeMachine::current_process(),
                    win32_error,
                    describe_win32_error(win32_error),
                )));
        }

        self.index_loaded_module_symbols(index, module, &raw_bytes)
            .with_context(|| {
                format!(
                    "failed to index exported native symbols for {}",
                    entry.file_name
                )
            })?;

        Ok(module)
    }

    fn index_loaded_module_symbols(
        &self,
        index: usize,
        module: HMEMORYMODULE,
        raw_bytes: &[u8],
    ) -> Result<()> {
        let exported_names = parse_exported_symbol_names(raw_bytes).with_context(|| {
            format!(
                "failed to parse export table for {}",
                self.entries[index].file_name
            )
        })?;
        let mut exported_symbols = HashMap::new();
        let mut alias_count = 0usize;

        for exported_name in exported_names {
            let Some(address) = resolve_memory_symbol_address(module, &exported_name)? else {
                continue;
            };
            exported_symbols.insert(exported_name.clone(), address);
            for alias in build_symbol_aliases(&self.entries[index].file_name, &exported_name) {
                if exported_symbols.insert(alias.clone(), address).is_none() {
                    alias_count += 1;
                }
            }
        }

        {
            let mut entry_symbols = self.entries[index]
                .exported_symbols
                .lock()
                .expect("native library registry poisoned");
            *entry_symbols = exported_symbols.clone();
        }

        log_event(
            "native-registry.symbols",
            format!(
                "file={} exported_count={} alias_count={}",
                self.entries[index].file_name,
                exported_symbols.len().saturating_sub(alias_count),
                alias_count
            ),
        );

        Ok(())
    }

    pub(super) fn lookup_index_by_handle(&self, module: HMODULE) -> Option<usize> {
        self.handle_to_index
            .lock()
            .expect("native library registry poisoned")
            .get(&(module as usize))
            .copied()
    }

    fn lookup_symbol_for_index(&self, index: usize, symbol_name: &str) -> Option<usize> {
        self.entries[index]
            .exported_symbols
            .lock()
            .expect("native library registry poisoned")
            .get(symbol_name)
            .copied()
    }

    pub(super) fn lookup_managed_index(&self, request: &str) -> Option<usize> {
        self.lookup_index(request)
    }

    pub(super) fn cached_jni_version(&self, index: usize) -> Option<jint> {
        *self.entries[index]
            .jni_version
            .lock()
            .expect("native library registry poisoned")
    }

    pub(super) fn set_cached_jni_version(&self, index: usize, version: Option<jint>) {
        *self.entries[index]
            .jni_version
            .lock()
            .expect("native library registry poisoned") = version;
    }

    pub(super) fn resolve_jni_lifecycle_symbol(
        &self,
        index: usize,
        base_symbol: &str,
    ) -> Option<ResolvedNativeSymbol> {
        for candidate in build_jni_symbol_candidates(self.entry_file_name(index), base_symbol) {
            if let Some(address) = self.lookup_symbol_for_index(index, &candidate) {
                return Some(ResolvedNativeSymbol {
                    index,
                    address,
                    symbol_name: candidate,
                });
            }
        }

        None
    }

    pub(super) fn entry_file_name(&self, index: usize) -> &str {
        &self.entries[index].file_name
    }
}

fn decode_native_payload(entry: &NativeLibraryEntry, payload_bytes: &[u8]) -> Result<Vec<u8>> {
    let raw_bytes = match entry.storage_encoding.as_str() {
        "zstd" => zstd::stream::decode_all(payload_bytes)
            .with_context(|| format!("failed to zstd-decompress {}", entry.file_name))?,
        "identity" => payload_bytes.to_vec(),
        other => bail!(
            "unsupported native payload storage encoding {other} for {}",
            entry.file_name
        ),
    };

    let actual_size = raw_bytes.len() as u64;
    if actual_size != entry.size_bytes {
        bail!(
            "decoded native size mismatch for {}: expected {}, got {}",
            entry.file_name,
            entry.size_bytes,
            actual_size
        );
    }

    let actual_sha256 = bytes_to_hex(&Sha256::digest(&raw_bytes));
    if actual_sha256 != entry.sha256 {
        bail!(
            "decoded native SHA-256 mismatch for {}: expected {}, got {}",
            entry.file_name,
            entry.sha256,
            actual_sha256
        );
    }

    Ok(raw_bytes)
}

fn detect_pe_machine(raw_bytes: &[u8]) -> Result<PeMachine> {
    let dos_signature =
        read_u16_le(raw_bytes, 0).context("native payload is smaller than IMAGE_DOS_HEADER")?;
    if dos_signature != IMAGE_DOS_SIGNATURE {
        bail!("native payload does not start with an MZ DOS header");
    }

    let pe_offset =
        read_u32_le(raw_bytes, 0x3c).context("native payload is missing DOS e_lfanew")? as usize;
    let pe_signature = read_u32_le(raw_bytes, pe_offset)
        .with_context(|| format!("native payload is missing PE signature at offset {pe_offset}"))?;
    if pe_signature != IMAGE_NT_SIGNATURE {
        bail!("native payload does not contain a PE signature");
    }

    let machine = read_u16_le(raw_bytes, pe_offset + 4).with_context(|| {
        format!(
            "native payload is missing PE machine field at offset {}",
            pe_offset + 4
        )
    })?;
    Ok(PeMachine::from_raw(machine))
}

fn parse_exported_symbol_names(raw_bytes: &[u8]) -> Result<Vec<String>> {
    let pe_offset =
        read_u32_le(raw_bytes, 0x3c).context("native payload is missing DOS e_lfanew")? as usize;
    let number_of_sections = read_u16_le(raw_bytes, pe_offset + 6)
        .context("native payload is missing PE section count")?
        as usize;
    let optional_header_size = read_u16_le(raw_bytes, pe_offset + 20)
        .context("native payload is missing optional header size")?
        as usize;
    let optional_header_offset = pe_offset + 24;
    let optional_magic = read_u16_le(raw_bytes, optional_header_offset)
        .context("native payload is missing optional header magic")?;
    let data_directory_offset = match optional_magic {
        0x010b => optional_header_offset + 96,
        0x020b => optional_header_offset + 112,
        other => bail!("unsupported PE optional header magic 0x{other:04x}"),
    };
    let export_directory_rva = read_u32_le(raw_bytes, data_directory_offset)
        .context("native payload is missing export directory RVA")?;
    let export_directory_size = read_u32_le(raw_bytes, data_directory_offset + 4)
        .context("native payload is missing export directory size")?;
    if export_directory_rva == 0 || export_directory_size == 0 {
        return Ok(Vec::new());
    }

    let section_table_offset = optional_header_offset + optional_header_size;
    let export_directory_offset = rva_to_file_offset(
        raw_bytes,
        export_directory_rva,
        number_of_sections,
        section_table_offset,
    )
    .context("failed to map export directory RVA to file offset")?;
    let number_of_names = read_u32_le(raw_bytes, export_directory_offset + 24)
        .context("native payload is missing export name count")? as usize;
    let address_of_names_rva = read_u32_le(raw_bytes, export_directory_offset + 32)
        .context("native payload is missing export names RVA")?;
    if number_of_names == 0 || address_of_names_rva == 0 {
        return Ok(Vec::new());
    }

    let address_of_names_offset = rva_to_file_offset(
        raw_bytes,
        address_of_names_rva,
        number_of_sections,
        section_table_offset,
    )
    .context("failed to map export names RVA to file offset")?;
    let mut names = Vec::with_capacity(number_of_names);

    for index in 0..number_of_names {
        let name_rva =
            read_u32_le(raw_bytes, address_of_names_offset + index * 4).with_context(|| {
                format!("native payload is missing export name RVA at index {index}")
            })?;
        let name_offset = rva_to_file_offset(
            raw_bytes,
            name_rva,
            number_of_sections,
            section_table_offset,
        )
        .with_context(|| format!("failed to map export name RVA at index {index}"))?;
        names.push(read_c_string(raw_bytes, name_offset)?.to_owned());
    }

    Ok(names)
}

fn resolve_memory_symbol_address(
    module: HMEMORYMODULE,
    symbol_name: &str,
) -> Result<Option<usize>> {
    let c_symbol_name = std::ffi::CString::new(symbol_name)
        .with_context(|| format!("exported symbol contains interior NUL: {symbol_name}"))?;
    let address = unsafe { MemoryGetProcAddress(module, c_symbol_name.as_ptr()) };
    Ok((!address.is_null()).then_some(address as usize))
}

fn build_symbol_aliases(file_name: &str, exported_name: &str) -> Vec<String> {
    match exported_name {
        "JNI_OnLoad" => build_jni_aliases(file_name, "JNI_OnLoad", "@8"),
        "JNI_OnUnload" => build_jni_aliases(file_name, "JNI_OnUnload", "@8"),
        _ => Vec::new(),
    }
}

fn build_jni_aliases(file_name: &str, base_symbol: &str, decorated_suffix: &str) -> Vec<String> {
    let mut aliases = Vec::new();
    for stem in native_library_stem_aliases(file_name) {
        aliases.push(format!("{base_symbol}_{stem}"));
        aliases.push(format!("_{base_symbol}_{stem}{decorated_suffix}"));
    }
    aliases
}

fn build_jni_symbol_candidates(file_name: &str, base_symbol: &str) -> Vec<String> {
    let mut candidates = Vec::new();
    push_unique_string(&mut candidates, base_symbol.to_owned());
    push_unique_string(&mut candidates, format!("_{base_symbol}@8"));
    for alias in build_jni_aliases(file_name, base_symbol, "@8") {
        push_unique_string(&mut candidates, alias);
    }
    candidates
}

fn native_library_stem_aliases(file_name: &str) -> Vec<String> {
    let Some(stem) = Path::new(file_name)
        .file_stem()
        .and_then(|value| value.to_str())
    else {
        return Vec::new();
    };

    let mut aliases = Vec::new();
    push_unique_string(&mut aliases, stem.to_owned());
    push_unique_string(&mut aliases, stem.to_ascii_lowercase());

    for trimmed in [
        trim_arch_suffix(stem),
        trim_arch_suffix(&stem.to_ascii_lowercase()),
    ]
    .into_iter()
    .flatten()
    {
        push_unique_string(&mut aliases, trimmed);
    }

    aliases
}

fn trim_arch_suffix(value: &str) -> Option<String> {
    for suffix in ["_x64", "_x86", "_64", "_32", "64", "32"] {
        if let Some(trimmed) = value.strip_suffix(suffix) && !trimmed.is_empty() {
            return Some(trimmed.to_owned());
        }
    }
    None
}

fn push_unique_string(values: &mut Vec<String>, value: String) {
    if !value.is_empty() && !values.iter().any(|existing| existing == &value) {
        values.push(value);
    }
}

fn rva_to_file_offset(
    raw_bytes: &[u8],
    rva: u32,
    number_of_sections: usize,
    section_table_offset: usize,
) -> Option<usize> {
    for index in 0..number_of_sections {
        let section_offset = section_table_offset + index * 40;
        let virtual_size = read_u32_le(raw_bytes, section_offset + 8)?;
        let virtual_address = read_u32_le(raw_bytes, section_offset + 12)?;
        let size_of_raw_data = read_u32_le(raw_bytes, section_offset + 16)?;
        let pointer_to_raw_data = read_u32_le(raw_bytes, section_offset + 20)?;
        let span = virtual_size.max(size_of_raw_data);
        if rva >= virtual_address && rva < virtual_address.saturating_add(span) {
            let offset = pointer_to_raw_data.checked_add(rva - virtual_address)?;
            return Some(offset as usize);
        }
    }
    None
}

fn read_c_string(raw_bytes: &[u8], offset: usize) -> Result<&str> {
    let slice = raw_bytes
        .get(offset..)
        .context("native payload is missing export string data")?;
    let end = slice
        .iter()
        .position(|byte| *byte == 0)
        .context("native payload export string is missing NUL terminator")?;
    std::str::from_utf8(&slice[..end]).context("native payload export string is not UTF-8")
}

fn read_u16_le(bytes: &[u8], offset: usize) -> Option<u16> {
    let slice = bytes.get(offset..offset + 2)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn incompatible_machine_error(entry: &NativeLibraryEntry, machine: PeMachine) -> anyhow::Error {
    anyhow!(
        "native library {} targets {} but current launcher process is {}; payload={}",
        entry.file_name,
        machine,
        PeMachine::current_process(),
        entry.payload_path.display(),
    )
}

fn describe_win32_error(error: u32) -> &'static str {
    match error {
        0 => "ERROR_SUCCESS",
        ERROR_BAD_EXE_FORMAT => "ERROR_BAD_EXE_FORMAT",
        ERROR_MOD_NOT_FOUND => "ERROR_MOD_NOT_FOUND",
        ERROR_PROC_NOT_FOUND => "ERROR_PROC_NOT_FOUND",
        ERROR_OUTOFMEMORY => "ERROR_OUTOFMEMORY",
        ERROR_DLL_INIT_FAILED => "ERROR_DLL_INIT_FAILED",
        _ => "UNKNOWN_WIN32_ERROR",
    }
}
