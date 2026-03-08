use std::{
    collections::HashMap,
    ffi::{c_void as std_c_void, CStr},
    fmt, fs,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicI64, Ordering},
        Mutex, OnceLock,
    },
};

use anyhow::{anyhow, bail, Context, Result};
use jni::{
    objects::{JByteArray, JObject, JString, JValue},
    strings::JNIString,
    sys::{
        jboolean, jbyteArray, jclass, jint, jlong, jobject, jstring, JavaVM as RawJavaVm,
        JNI_FALSE, JNI_TRUE, JNI_VERSION_10, JNI_VERSION_19, JNI_VERSION_1_1, JNI_VERSION_1_2,
        JNI_VERSION_1_4, JNI_VERSION_1_6, JNI_VERSION_1_8, JNI_VERSION_20, JNI_VERSION_21,
        JNI_VERSION_24, JNI_VERSION_9,
    },
    Env, EnvUnowned, Outcome,
};
use memory_module_sys::{
    MemoryDefaultAlloc, MemoryDefaultFree, MemoryDefaultFreeLibrary, MemoryDefaultGetProcAddress,
    MemoryDefaultLoadLibrary, MemoryGetProcAddress, MemoryLoadLibraryEx, HCUSTOMMODULE,
    HMEMORYMODULE,
};
use minhook::MinHook;
use sha2::{Digest, Sha256};
use winapi::{ctypes::c_void as winapi_c_void, shared::minwindef::FARPROC as RawFarproc};
use windows_sys::Win32::Foundation::{
    GetLastError, SetLastError, BOOL, ERROR_BAD_EXE_FORMAT, ERROR_DLL_INIT_FAILED,
    ERROR_MOD_NOT_FOUND, ERROR_OUTOFMEMORY, ERROR_PROC_NOT_FOUND, FARPROC, HANDLE, HMODULE,
};

use crate::{
    app::LaunchNativeLibrary,
    class_loader_native_methods::lookup_resource_bytes_by_virtual_path,
    launch_logging::{format_error_chain, log_event, StepTimer},
};

mod hooks;
mod jni_support;
mod registry;
mod util;
mod virtual_resources;

use hooks::*;
use jni_support::*;
use util::*;
use virtual_resources::*;

type LoadLibraryExWFn = unsafe extern "system" fn(*const u16, HANDLE, u32) -> HMODULE;
type LoadLibraryExAFn = unsafe extern "system" fn(*const u8, HANDLE, u32) -> HMODULE;
type LoadLibraryWFn = unsafe extern "system" fn(*const u16) -> HMODULE;
type LoadLibraryAFn = unsafe extern "system" fn(*const u8) -> HMODULE;
type GetProcAddressFn = unsafe extern "system" fn(HMODULE, *const u8) -> FARPROC;
type FreeLibraryFn = unsafe extern "system" fn(HMODULE) -> BOOL;
type JvmLoadLibraryFn = unsafe extern "system" fn(*const i8, jboolean) -> *mut std_c_void;
type JvmFindLibraryEntryFn =
    unsafe extern "system" fn(*mut std_c_void, *const i8) -> *mut std_c_void;
type JavaNativeLibrariesFindBuiltinLibFn =
    unsafe extern "system" fn(*mut jni::sys::JNIEnv, jclass, jstring) -> jstring;
type JavaNativeLibrariesLoadFn = unsafe extern "system" fn(
    *mut jni::sys::JNIEnv,
    jclass,
    jobject,
    jstring,
    jboolean,
    jboolean,
) -> jboolean;
type JavaNativeLibrariesUnloadFn =
    unsafe extern "system" fn(*mut jni::sys::JNIEnv, jclass, jstring, jboolean, jlong);
type JavaNativeLibraryFindEntry0Fn =
    unsafe extern "system" fn(*mut jni::sys::JNIEnv, jclass, jlong, jstring) -> jlong;
type JavaWinNtFileSystemGetBooleanAttributes0Fn =
    unsafe extern "system" fn(*mut jni::sys::JNIEnv, jobject, jobject) -> jint;
type JavaWinNtFileSystemGetLength0Fn =
    unsafe extern "system" fn(*mut jni::sys::JNIEnv, jobject, jobject) -> jlong;
type JavaFileInputStreamOpen0Fn =
    unsafe extern "system" fn(*mut jni::sys::JNIEnv, jobject, jstring);
type JavaFileInputStreamRead0Fn = unsafe extern "system" fn(*mut jni::sys::JNIEnv, jobject) -> jint;
type JavaFileInputStreamReadBytesFn =
    unsafe extern "system" fn(*mut jni::sys::JNIEnv, jobject, jbyteArray, jint, jint) -> jint;
type JavaFileInputStreamLength0Fn =
    unsafe extern "system" fn(*mut jni::sys::JNIEnv, jobject) -> jlong;
type JavaFileInputStreamPosition0Fn =
    unsafe extern "system" fn(*mut jni::sys::JNIEnv, jobject) -> jlong;
type JavaFileInputStreamSkip0Fn =
    unsafe extern "system" fn(*mut jni::sys::JNIEnv, jobject, jlong) -> jlong;
type JavaFileInputStreamAvailable0Fn =
    unsafe extern "system" fn(*mut jni::sys::JNIEnv, jobject) -> jint;
type JavaFileDescriptorClose0Fn = unsafe extern "system" fn(*mut jni::sys::JNIEnv, jobject);

static REGISTRY: OnceLock<&'static NativeLibraryRegistry> = OnceLock::new();
static LOAD_LIBRARY_EX_W_ORIGINAL: OnceLock<LoadLibraryExWFn> = OnceLock::new();
static LOAD_LIBRARY_EX_A_ORIGINAL: OnceLock<LoadLibraryExAFn> = OnceLock::new();
static LOAD_LIBRARY_W_ORIGINAL: OnceLock<LoadLibraryWFn> = OnceLock::new();
static LOAD_LIBRARY_A_ORIGINAL: OnceLock<LoadLibraryAFn> = OnceLock::new();
static GET_PROC_ADDRESS_ORIGINAL: OnceLock<GetProcAddressFn> = OnceLock::new();
static FREE_LIBRARY_ORIGINAL: OnceLock<FreeLibraryFn> = OnceLock::new();
static HOOKS_READY: OnceLock<()> = OnceLock::new();
static JVM_LOAD_LIBRARY_ORIGINAL: OnceLock<JvmLoadLibraryFn> = OnceLock::new();
static JVM_FIND_LIBRARY_ENTRY_ORIGINAL: OnceLock<JvmFindLibraryEntryFn> = OnceLock::new();
static JVM_HOOKS_READY: OnceLock<()> = OnceLock::new();
static JAVA_NATIVE_LIBRARIES_FIND_BUILTIN_LIB_ORIGINAL: OnceLock<
    JavaNativeLibrariesFindBuiltinLibFn,
> = OnceLock::new();
static JAVA_NATIVE_LIBRARIES_LOAD_ORIGINAL: OnceLock<JavaNativeLibrariesLoadFn> = OnceLock::new();
static JAVA_NATIVE_LIBRARIES_UNLOAD_ORIGINAL: OnceLock<JavaNativeLibrariesUnloadFn> =
    OnceLock::new();
static JAVA_NATIVE_LIBRARY_FIND_ENTRY0_ORIGINAL: OnceLock<JavaNativeLibraryFindEntry0Fn> =
    OnceLock::new();
static JAVA_WINNT_FILESYSTEM_GET_BOOLEAN_ATTRIBUTES0_ORIGINAL: OnceLock<
    JavaWinNtFileSystemGetBooleanAttributes0Fn,
> = OnceLock::new();
static JAVA_WINNT_FILESYSTEM_GET_LENGTH0_ORIGINAL: OnceLock<JavaWinNtFileSystemGetLength0Fn> =
    OnceLock::new();
static JAVA_FILE_INPUT_STREAM_OPEN0_ORIGINAL: OnceLock<JavaFileInputStreamOpen0Fn> =
    OnceLock::new();
static JAVA_FILE_INPUT_STREAM_READ0_ORIGINAL: OnceLock<JavaFileInputStreamRead0Fn> =
    OnceLock::new();
static JAVA_FILE_INPUT_STREAM_READ_BYTES_ORIGINAL: OnceLock<JavaFileInputStreamReadBytesFn> =
    OnceLock::new();
static JAVA_FILE_INPUT_STREAM_LENGTH0_ORIGINAL: OnceLock<JavaFileInputStreamLength0Fn> =
    OnceLock::new();
static JAVA_FILE_INPUT_STREAM_POSITION0_ORIGINAL: OnceLock<JavaFileInputStreamPosition0Fn> =
    OnceLock::new();
static JAVA_FILE_INPUT_STREAM_SKIP0_ORIGINAL: OnceLock<JavaFileInputStreamSkip0Fn> =
    OnceLock::new();
static JAVA_FILE_INPUT_STREAM_AVAILABLE0_ORIGINAL: OnceLock<JavaFileInputStreamAvailable0Fn> =
    OnceLock::new();
static JAVA_FILE_DESCRIPTOR_CLOSE0_ORIGINAL: OnceLock<JavaFileDescriptorClose0Fn> = OnceLock::new();
static VIRTUAL_RESOURCE_STREAMS: OnceLock<Mutex<HashMap<i64, VirtualResourceFileStream>>> =
    OnceLock::new();
static NEXT_VIRTUAL_RESOURCE_STREAM_HANDLE: AtomicI64 = AtomicI64::new(-2);

const IMAGE_DOS_SIGNATURE: u16 = 0x5a4d;
const IMAGE_NT_SIGNATURE: u32 = 0x0000_4550;
const JAVA_IO_BA_EXISTS: jint = 0x01;
const JAVA_IO_BA_REGULAR: jint = 0x02;
const VIRTUAL_RESOURCE_FD_SENTINEL: jint = -1;

pub struct InstalledNativeLibraryRegistry {
    managed_count: usize,
    preloaded_count: usize,
    skipped_incompatible_count: usize,
}

impl InstalledNativeLibraryRegistry {
    pub fn install(libraries: &[LaunchNativeLibrary]) -> Result<Self> {
        if libraries.is_empty() {
            return Ok(Self {
                managed_count: 0,
                preloaded_count: 0,
                skipped_incompatible_count: 0,
            });
        }

        let registry = if let Some(registry) = REGISTRY.get() {
            *registry
        } else {
            let registry = Box::new(NativeLibraryRegistry::new(libraries)?);
            let registry: &'static NativeLibraryRegistry = Box::leak(registry);
            REGISTRY
                .set(registry)
                .map_err(|_| anyhow!("native library registry already installed"))?;
            install_hooks()?;
            registry.preload_all()?;
            registry
        };

        let summary = registry.install_summary();

        Ok(Self {
            managed_count: summary.managed_count,
            preloaded_count: summary.preloaded_count,
            skipped_incompatible_count: summary.skipped_incompatible_count,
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

    pub fn install_jvm_library_hooks(&self) -> Result<()> {
        if self.managed_count == 0 {
            return Ok(());
        }
        install_jvm_library_hooks()
    }
}

fn virtual_resource_streams() -> &'static Mutex<HashMap<i64, VirtualResourceFileStream>> {
    VIRTUAL_RESOURCE_STREAMS.get_or_init(|| Mutex::new(HashMap::new()))
}

struct NativeLibraryRegistry {
    entries: Vec<NativeLibraryEntry>,
    by_virtual_path: HashMap<String, usize>,
    by_file_name: HashMap<String, usize>,
    handle_to_index: Mutex<HashMap<usize, usize>>,
}

struct NativeLibraryEntry {
    file_name: String,
    payload_path: PathBuf,
    storage_encoding: String,
    sha256: String,
    size_bytes: u64,
    state: Mutex<NativeLibraryState>,
    jni_version: Mutex<Option<jint>>,
    exported_symbols: Mutex<HashMap<String, usize>>,
}

struct VirtualResourceFileStream {
    path: String,
    bytes: Vec<u8>,
    position: usize,
}

#[derive(Clone, Copy)]
struct NativeRegistryInstallSummary {
    managed_count: usize,
    preloaded_count: usize,
    skipped_incompatible_count: usize,
}

#[derive(Clone)]
struct ResolvedNativeSymbol {
    index: usize,
    address: usize,
    symbol_name: String,
}

enum NativeLibraryState {
    NotLoaded,
    Loading,
    Loaded(usize),
    Incompatible(PeMachine),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PeMachine {
    I386,
    Amd64,
    Arm64,
    Other(u16),
}

#[derive(Debug)]
enum NativeLibraryLoadFailure {
    IncompatibleMachine { machine: PeMachine },
    Other(anyhow::Error),
}

impl From<anyhow::Error> for NativeLibraryLoadFailure {
    fn from(error: anyhow::Error) -> Self {
        Self::Other(error)
    }
}

impl PeMachine {
    fn from_raw(machine: u16) -> Self {
        match machine {
            0x014c => Self::I386,
            0x8664 => Self::Amd64,
            0xaa64 => Self::Arm64,
            other => Self::Other(other),
        }
    }

    fn current_process() -> Self {
        #[cfg(target_arch = "x86")]
        {
            return Self::I386;
        }

        #[cfg(target_arch = "x86_64")]
        {
            return Self::Amd64;
        }

        #[cfg(target_arch = "aarch64")]
        {
            return Self::Arm64;
        }

        #[allow(unreachable_code)]
        Self::Other(0)
    }

    fn is_compatible_with_current_process(self) -> bool {
        self == Self::current_process()
    }
}

impl fmt::Display for PeMachine {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::I386 => formatter.write_str("x86"),
            Self::Amd64 => formatter.write_str("x64"),
            Self::Arm64 => formatter.write_str("arm64"),
            Self::Other(machine) => write!(formatter, "unknown(0x{machine:04x})"),
        }
    }
}
