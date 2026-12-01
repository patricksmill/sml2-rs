//! Background import/restore boundary, independent of the desktop UI.
use sml2_dx::{
    Bundle, ImportError, Presentation,
    cache::{self, CacheKey},
};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver},
    },
};

pub enum Event {
    Progress(&'static str),
    FileChosen(Option<PathBuf>),
    /// Built on the worker thread: parsing every level's tables stays off the UI.
    Finished(Result<(CacheKey, Presentation), String>),
}

pub struct Worker {
    pub events: Receiver<Event>,
    pub cancelled: Arc<AtomicBool>,
}

pub fn cache_root() -> Result<PathBuf, String> {
    if let Some(data) = crate::settings::launcher_data() {
        return Ok(data.join("cache").join("dx"));
    }
    directories::ProjectDirs::from("", "", "sml2-rs")
        .map(|dirs| dirs.cache_dir().join("dx"))
        .ok_or_else(|| "Cannot find the DX cache directory".into())
}

fn check(cancel: &AtomicBool) -> Result<(), ImportError> {
    if cancel.load(Ordering::Acquire) {
        Err(ImportError::Cancelled)
    } else {
        Ok(())
    }
}

/// What the app holds for an installation: its identity and every level's tables.
pub fn presentation(
    result: Result<(CacheKey, Bundle), ImportError>,
) -> Result<(CacheKey, Presentation), String> {
    let (key, bundle) = result.map_err(|e| e.to_string())?;
    Ok((key, Presentation::new(&bundle).map_err(|e| e.to_string())?))
}

/// A cancelled or failed replacement never changes the selected installation.
pub fn import_path(
    root: &Path,
    assets: &Path,
    path: &Path,
    cancel: &AtomicBool,
    progress: impl Fn(&'static str),
) -> Result<(CacheKey, Bundle), ImportError> {
    check(cancel)?;
    progress("Checking base assets…");
    let key = CacheKey::new(sml2_dx::base_fingerprint(assets)?);
    check(cancel)?;
    progress("Reading and verifying DX ROM or IPS patch…");
    let bytes = read_input(assets, path)?;
    check(cancel)?;
    progress("Extracting every level's DX graphics…");
    let bundle = sml2_dx::extract(&bytes)?;
    check(cancel)?;
    let payload = bundle.encode()?;
    progress("Validating and installing DX graphics…");
    cache::publish(
        root,
        &key,
        &payload,
        |bytes| Bundle::decode(bytes).map(|_| ()),
        cancel,
    )?;
    check(cancel)?;
    Ok((key, bundle))
}

/// A patch can be up to eight times the ROM: one-byte literal records carry
/// six bytes of overhead, and redundant records are bounded too.
fn limit(is_patch: bool) -> usize {
    if is_patch {
        8 * sml2_dx::ROM_LEN
    } else {
        sml2_dx::ROM_LEN
    }
}

fn is_patch(name: &Path) -> bool {
    name.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("ips"))
}

/// The DX ROM, its IPS patch, or a zip holding exactly one of them.
fn read_file(path: &Path) -> Result<(bool, Vec<u8>), ImportError> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut magic = Vec::new();
    (&mut file).take(4).read_to_end(&mut magic)?;
    if magic == crate::vanilla_import::ZIP_MAGIC {
        let (name, bytes) = crate::vanilla_import::read_zip_entry(
            path,
            &["gb", "gbc", "ips"],
            "DX ROM or .ips patch",
            limit(true) as u64 + 1,
        )
        .map_err(ImportError::Io)?;
        return Ok((is_patch(Path::new(&name)), bytes));
    }
    let is_patch = is_patch(path);
    let mut bytes = magic;
    file.take(limit(is_patch) as u64 + 1 - bytes.len() as u64)
        .read_to_end(&mut bytes)?;
    Ok((is_patch, bytes))
}

fn read_input(assets: &Path, path: &Path) -> Result<Vec<u8>, ImportError> {
    let (is_patch, bytes) = read_file(path)?;
    if is_patch {
        if bytes.len() > limit(true) {
            return Err(ImportError::InvalidPatch("the patch is too large".into()));
        }
        let base = crate::vanilla_import::read_rom(&assets.join(sml2_dx::SOURCE_ROM))
            .map_err(|error| ImportError::InvalidPatch(format!(
                "the original ROM is unavailable. Replace the original ROM in step 1, then add the IPS again. {error}"
            )))?;
        sml2_extract::vanilla::identify(&base).map_err(|_| {
            ImportError::InvalidPatch(
                "the original ROM is invalid. Replace it in step 1, then add the IPS again.".into(),
            )
        })?;
        sml2_dx::apply_ips(&base, &bytes)
    } else {
        Ok(bytes)
    }
}

/// `--dx` at launch: the installed DX graphics while they still match the
/// base assets and this importer, otherwise a fresh import of `path`.
pub fn launch(
    root: &Path,
    assets: &Path,
    installed: Option<CacheKey>,
    path: &Path,
    cancel: &AtomicBool,
    progress: impl Fn(&'static str),
) -> Result<(CacheKey, Bundle), ImportError> {
    if let Some(key) = installed {
        progress("Checking installed DX graphics…");
        match restore(root, assets, key, cancel) {
            Err(ImportError::Cancelled) => return Err(ImportError::Cancelled),
            Ok(found) => return Ok(found),
            Err(_) => {}
        }
    }
    import_path(root, assets, path, cancel, progress)
}

pub fn restore(
    root: &Path,
    assets: &Path,
    key: CacheKey,
    cancel: &AtomicBool,
) -> Result<(CacheKey, Bundle), ImportError> {
    check(cancel)?;
    let expected = CacheKey::new(sml2_dx::base_fingerprint(assets)?);
    if key != expected {
        return Err(ImportError::InvalidBundle(
            "the installed DX graphics came from other base assets or an older importer; re-import the ROM"
                .into(),
        ));
    }
    let bytes = cache::load(root, &key, |bytes| Bundle::decode(bytes).map(|_| ()))?;
    check(cancel)?;
    Ok((key, Bundle::decode(&bytes)?))
}

impl Worker {
    /// rfd uses None for both cancellation and backend failures. Let the UI
    /// offer its own browser instead of turning either result into an error.
    pub fn choose_file(picker: impl FnOnce() -> Option<PathBuf> + Send + 'static) -> Self {
        let (sender, events) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        std::thread::spawn(move || {
            let _ = sender.send(Event::FileChosen(picker()));
        });
        Self { events, cancelled }
    }

    pub fn start(
        job: impl FnOnce(&AtomicBool, &dyn Fn(&'static str)) -> Result<(CacheKey, Presentation), String>
        + Send
        + 'static,
    ) -> Self {
        let (sender, events) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancel = cancelled.clone();
        std::thread::spawn(move || {
            let progress = |text| {
                let _ = sender.send(Event::Progress(text));
            };
            let result = job(&cancel, &progress);
            let _ = sender.send(Event::Finished(result));
        });
        Self { events, cancelled }
    }
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.cancel();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancellation_precedes_filesystem_work() {
        let cancel = AtomicBool::new(true);
        let p = Path::new("/nonexistent/dx-test");
        assert!(matches!(
            import_path(p, p, p, &cancel, |_| {}),
            Err(ImportError::Cancelled)
        ));
        assert!(matches!(
            restore(p, p, CacheKey::new("0".repeat(64)), &cancel),
            Err(ImportError::Cancelled)
        ));
    }
    #[test]
    fn worker_reports_progress_and_failure() {
        let worker = Worker::start(|_, progress| {
            progress("verifying");
            Err("unsupported ROM".into())
        });
        assert!(matches!(
            worker.events.recv().unwrap(),
            Event::Progress("verifying")
        ));
        assert!(
            matches!(worker.events.recv().unwrap(), Event::Finished(Err(e)) if e == "unsupported ROM")
        );
    }

    #[test]
    fn ips_import_reports_missing_or_invalid_original_without_publishing() {
        let temp = tempfile::tempdir().unwrap();
        let assets = temp.path().join("vanilla");
        std::fs::create_dir_all(assets.join("levels")).unwrap();
        std::fs::write(assets.join("levels/level01.manifest.json"), b"{}").unwrap();
        let patch = temp.path().join("dx.IPS");
        std::fs::write(&patch, b"PATCHEOF").unwrap();
        let root = temp.path().join("dx");
        let cancel = AtomicBool::new(false);
        let error = import_path(&root, &assets, &patch, &cancel, |_| {}).unwrap_err();
        assert!(error.to_string().contains("step 1"));
        std::fs::write(assets.join(sml2_dx::SOURCE_ROM), b"wrong original").unwrap();
        let error = import_path(&root, &assets, &patch, &cancel, |_| {}).unwrap_err();
        assert!(error.to_string().contains("original ROM is invalid"));
        assert!(!root.exists());
    }

    #[test]
    fn a_zip_gives_its_one_dx_rom_or_patch() {
        use std::io::Write;
        let root = tempfile::tempdir().unwrap();
        let write_zip = |name: &str, entries: &[&str]| {
            let path = root.path().join(name);
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            for entry in entries {
                zip.start_file(*entry, options).unwrap();
                zip.write_all(entry.as_bytes()).unwrap();
            }
            zip.finish().unwrap();
            path
        };
        let patch = write_zip("patch.zip", &["readme.txt", "SML2DX v1.8.1.IPS"]);
        assert_eq!(
            read_file(&patch).unwrap(),
            (true, b"SML2DX v1.8.1.IPS".to_vec())
        );
        let rom = write_zip("rom.zip", &["SML2DX.gbc"]);
        assert_eq!(read_file(&rom).unwrap(), (false, b"SML2DX.gbc".to_vec()));
        let error = read_file(&write_zip("none.zip", &["readme.txt"])).unwrap_err();
        assert!(error.to_string().contains("no DX ROM or .ips patch"));
        assert!(read_file(&write_zip("two.zip", &["a.ips", "b.gbc"])).is_err());
    }

    #[test]
    fn a_plain_file_is_read_to_one_byte_past_its_limit() {
        let root = tempfile::tempdir().unwrap();
        let rom = root.path().join("dx.gbc");
        std::fs::write(&rom, vec![0; sml2_dx::ROM_LEN + 10]).unwrap();
        let (is_patch, bytes) = read_file(&rom).unwrap();
        assert!(!is_patch);
        assert_eq!(bytes.len(), sml2_dx::ROM_LEN + 1);
    }

    #[test]
    fn launch_without_an_install_imports_the_given_file() {
        let temp = tempfile::tempdir().unwrap();
        let assets = temp.path().join("vanilla");
        std::fs::create_dir_all(assets.join("levels")).unwrap();
        std::fs::write(assets.join("levels/level01.manifest.json"), b"{}").unwrap();
        let patch = temp.path().join("dx.ips");
        std::fs::write(&patch, b"PATCHEOF").unwrap();
        let root = temp.path().join("dx");
        let cancel = AtomicBool::new(false);
        // A stale install falls through to the file, which needs the original ROM.
        let stale = Some(CacheKey::new("0".repeat(64)));
        for installed in [None, stale] {
            let error = launch(&root, &assets, installed, &patch, &cancel, |_| {}).unwrap_err();
            assert!(error.to_string().contains("step 1"));
        }
        assert!(!root.exists());
    }

    #[test]
    #[ignore = "requires SML2_ROM and SML2_DX_ROM pointing to local user-supplied ROMs"]
    fn original_gbc_then_ips_and_patched_rom_install_the_same_dx_bundle() {
        let temp = tempfile::tempdir().unwrap();
        let original = std::fs::read(std::env::var_os("SML2_ROM").expect("set SML2_ROM")).unwrap();
        let dx_path = PathBuf::from(std::env::var_os("SML2_DX_ROM").expect("set SML2_DX_ROM"));
        let dx = std::fs::read(&dx_path).unwrap();
        sml2_dx::identify(&dx).unwrap();
        // File extensions do not substitute for original-ROM content validation.
        let original_path = temp.path().join("original.gbc");
        std::fs::write(&original_path, &original).unwrap();
        let assets = temp.path().join("vanilla");
        crate::vanilla_import::install_rom(
            &assets,
            &crate::vanilla_import::read_rom(&original_path).unwrap(),
        )
        .unwrap();
        assert_eq!(
            std::fs::read(assets.join(sml2_dx::SOURCE_ROM)).unwrap(),
            original
        );
        std::fs::remove_file(original_path).unwrap();
        // Build an IPS in memory from the audited output. No ROM or patch fixture
        // is checked in, and import uses only the retained original from here on.
        let mut patch = b"PATCH".to_vec();
        for (index, chunk) in dx.chunks(0xFFFF).enumerate() {
            let offset = (index * 0xFFFF) as u32;
            patch.extend_from_slice(&offset.to_be_bytes()[1..]);
            patch.extend_from_slice(&(chunk.len() as u16).to_be_bytes());
            patch.extend_from_slice(chunk);
        }
        patch.extend_from_slice(b"EOF");
        let patch_path = temp.path().join("dx.ips");
        std::fs::write(&patch_path, patch).unwrap();
        let root = temp.path().join("dx");
        let cancel = AtomicBool::new(false);
        let (ips_key, ips_bundle) =
            import_path(&root, &assets, &patch_path, &cancel, |_| {}).unwrap();
        let (rom_key, rom_bundle) = import_path(&root, &assets, &dx_path, &cancel, |_| {}).unwrap();
        assert_eq!(ips_key, rom_key);
        assert_eq!(ips_bundle.encode().unwrap(), rom_bundle.encode().unwrap());
        restore(&root, &assets, ips_key.clone(), &cancel).unwrap();
        // A valid IPS with an unsupported output must leave the install usable.
        std::fs::write(&patch_path, b"PATCHEOF").unwrap();
        assert!(matches!(
            import_path(&root, &assets, &patch_path, &cancel, |_| {}),
            Err(ImportError::UnsupportedRevision { .. })
        ));
        restore(&root, &assets, ips_key, &cancel).unwrap();
    }
}
