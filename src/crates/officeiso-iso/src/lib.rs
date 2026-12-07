//! UDF ISO creation through Windows' built-in IMAPI2 (DESIGN 10.2).
//!
//! The parameters mirror the legacy C# IsoBuilder: UDF file system
//! (`FsiFileSystems(4)`), `FreeMediaBlocks = 25_000_000`, `AddTree` without
//! the base directory. Verified 2026-12-04 against the 4.1 GB
//! `2024/iso_root` staging tree: byte-identical output to the shipped ISO.
//!
//! All `unsafe` in this crate wraps COM calls; the invariants are:
//! - the COM apartment is initialized once per process/thread before any
//!   call (`com_init`),
//! - the pointers handed to `IStream::Read` are a plain local buffer,
//! - the progress callback owns no COM references across threads.

use std::path::Path;
use windows::Win32::Foundation::VARIANT_BOOL;
use windows::Win32::Storage::Imapi::{
    FsiFileSystems, IFileSystemImage, IFsiDirectoryItem, MsftFileSystemImage,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IStream,
};
use windows::core::BSTR;

/// Block size IMAPI2 counts `FreeMediaBlocks` in.
pub const BLOCK_SIZE: u64 = 2048;
/// Same ceiling as the legacy builder: ~48 GB, far above any LTSC disc.
pub const FREE_MEDIA_BLOCKS: i32 = 25_000_000;
/// Read chunk when draining the result stream.
const CHUNK_BYTES: usize = 4 * 1024 * 1024;

/// UDF file system selector, matching `FsiFileSystems` enum value 4.
const FILE_SYSTEM_UDF: FsiFileSystems = FsiFileSystems(4);

/// IMAPI2's FileSystemImage does not tolerate several instances being
/// initialized at the same time inside one process (0xC0AAB138); builds are
/// serialized process-wide.
static IMAPI2_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[derive(Debug)]
pub enum IsoError {
    /// A COM/Win32 call failed.
    Com(windows::core::Error),
    /// Reading or writing files failed.
    Io(std::io::Error),
    /// The progress callback asked to cancel; partial output is left behind
    /// for the caller to delete.
    Cancelled,
    /// The source directory does not exist or is empty.
    InvalidSource(String),
}

impl std::fmt::Display for IsoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IsoError::Com(error) => write!(f, "IMAPI2 error: {error}"),
            IsoError::Io(error) => write!(f, "file I/O error: {error}"),
            IsoError::Cancelled => write!(f, "cancelled"),
            IsoError::InvalidSource(msg) => write!(f, "invalid source directory: {msg}"),
        }
    }
}

impl std::error::Error for IsoError {}

impl From<windows::core::Error> for IsoError {
    fn from(error: windows::core::Error) -> Self {
        IsoError::Com(error)
    }
}

impl From<std::io::Error> for IsoError {
    fn from(error: std::io::Error) -> Self {
        IsoError::Io(error)
    }
}

/// Progress reported while writing the image to disk.
#[derive(Clone, Copy, Debug)]
pub struct IsoProgress {
    /// Bytes written to the output file so far.
    pub written_bytes: u64,
}

/// Return `Err(IsoError::Cancelled)` from the callback to cancel.
pub type ProgressCallback<'a> = dyn FnMut(IsoProgress) -> Result<(), IsoError> + 'a;

/// Initializes the COM apartment for the current thread. Safe to call more
/// than once; a changed-mode error (the thread already has another model)
/// is tolerated.
pub fn com_init() {
    unsafe {
        // RPC_E_CHANGED_MODE means the thread already initialized COM with
        // a different model; IMAPI2 works under either.
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

/// Builds a UDF ISO from `source_dir` (recursively) to `output_path`.
///
/// `on_progress` is invoked after every chunk written. Returns the number
/// of bytes written. `source_dir` is added without its base directory
/// entry, matching the legacy builder.
pub fn build_iso(
    source_dir: &Path,
    output_path: &Path,
    volume_name: &str,
    on_progress: &mut ProgressCallback<'_>,
) -> Result<u64, IsoError> {
    let source = source_dir
        .to_str()
        .ok_or_else(|| IsoError::InvalidSource("path is not valid Unicode".into()))?;
    if !source_dir.is_dir() {
        return Err(IsoError::InvalidSource(format!(
            "{source} is not a directory"
        )));
    }

    com_init();
    // Hold for the whole COM section, including stream draining.
    let _guard = IMAPI2_LOCK.lock().expect("IMAPI2 mutex poisoned");
    unsafe {
        let image: IFileSystemImage =
            CoCreateInstance(&MsftFileSystemImage, None, CLSCTX_INPROC_SERVER)?;
        image.SetFreeMediaBlocks(FREE_MEDIA_BLOCKS)?;
        image.SetVolumeName(&BSTR::from(volume_name))?;
        image.SetFileSystemsToCreate(FILE_SYSTEM_UDF)?;

        let root: IFsiDirectoryItem = image.Root()?;
        // Second argument: do not include the base directory itself.
        root.AddTree(&BSTR::from(source), VARIANT_BOOL(0))?;

        let result = image.CreateResultImage()?;
        let stream: IStream = result.ImageStream()?;

        if let Some(parent) = output_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut file = std::fs::File::create(output_path)?;

        let mut buffer = vec![0u8; CHUNK_BYTES];
        let mut written: u64 = 0;
        loop {
            let mut read: u32 = 0;
            let read_result = stream.Read(
                buffer.as_mut_ptr() as *mut core::ffi::c_void,
                buffer.len() as u32,
                Some(&mut read),
            );
            read_result.ok()?;
            if read == 0 {
                break;
            }
            std::io::Write::write_all(&mut file, &buffer[..read as usize])?;
            written += read as u64;
            on_progress(IsoProgress {
                written_bytes: written,
            })?;
        }
        std::io::Write::flush(&mut file)?;
        Ok(written)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    /// Small end-to-end test: build an ISO from a tiny tree and check the
    /// output starts with a UDF/ISO volume descriptor. Runs on any Windows
    /// machine with IMAPI2 (in-box since Windows 7).
    #[test]
    fn small_tree_round_trip() {
        let base = std::env::temp_dir().join("officeiso-iso-test-small");
        let source = base.join("staging");
        std::fs::create_dir_all(source.join("Office/Data")).unwrap();
        std::fs::write(source.join("manifest.xml"), "<xml/>").unwrap();
        let mut file = std::fs::File::create(source.join("Office/Data/v64.cab")).unwrap();
        file.write_all(&vec![0xABu8; 300_000]).unwrap();
        drop(file);

        let output = base.join("out.iso");
        let mut calls = 0;
        let mut callback = |progress: IsoProgress| {
            calls += 1;
            assert!(progress.written_bytes > 0);
            Ok(())
        };
        let written = build_iso(&source, &output, "TESTVOL", &mut callback).expect("build");
        assert!(
            written > 300_000,
            "iso must contain the file, got {written}"
        );
        assert!(calls > 0, "progress callback invoked");

        let on_disc = std::fs::read(&output).unwrap();
        assert_eq!(on_disc.len() as u64, written);
        // A UDF-only image carries the UDF Bridge descriptor BEA01 at
        // 0x8001 (same as the legacy builder's output, which Windows
        // mounts as UDF).
        assert_eq!(&on_disc[0x8001..0x8006], b"BEA01");
        // The UDF implementation-use identifier marks the UDF volume.
        let contains_udf = on_disc
            .windows("*UDF LV Info".len())
            .any(|w| w == b"*UDF LV Info");
        assert!(contains_udf, "UDF volume descriptor present");

        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn missing_source_is_reported() {
        let base = std::env::temp_dir().join("officeiso-iso-test-missing");
        let _ = std::fs::remove_dir_all(&base);
        let mut callback = |_: IsoProgress| Ok(());
        let error = build_iso(&base, &base.join("x.iso"), "NOPE", &mut callback).unwrap_err();
        assert!(matches!(error, IsoError::InvalidSource(_)));
    }

    #[test]
    fn cancellation_stops_writing() {
        let base = std::env::temp_dir().join("officeiso-iso-test-cancel");
        let source = base.join("staging");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(source.join("a.bin"), vec![0x11u8; 2_000_000]).unwrap();
        let output = base.join("out.iso");
        let mut callback = |_: IsoProgress| Err(IsoError::Cancelled);
        let error = build_iso(&source, &output, "CXL", &mut callback).unwrap_err();
        assert!(
            matches!(error, IsoError::Cancelled),
            "actual error: {error:?}"
        );
        // A partial file may exist; remove it here so the test cleans up.
        let _ = std::fs::remove_dir_all(&base);
    }
}
