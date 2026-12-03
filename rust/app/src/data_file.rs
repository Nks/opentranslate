use std::fs;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};

const CORRUPTED_BASE: &str = ".corrupted-";
const QUARANTINE_SEPARATOR_REPLACEMENTS: [char; 2] = [':', '.'];
const TEMPORARY_SUFFIX: &str = ".tmp-";

const GROUP_OR_OTHER_BITS: u32 = 0o077;

pub(crate) fn ensure_private_dir(dir: &Path) -> io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    match fs::metadata(dir) {
        Ok(found) => {
            if !found.is_dir() {
                return fs::DirBuilder::new().create(dir);
            }
            if found.permissions().mode() & GROUP_OR_OTHER_BITS == 0 {
                return Ok(());
            }
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
        }
        Err(missing) if missing.kind() == ErrorKind::NotFound => {
            match fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(dir)
            {
                Ok(()) => fs::set_permissions(dir, fs::Permissions::from_mode(0o700)),
                Err(raced) if raced.kind() == ErrorKind::AlreadyExists => Ok(()),
                Err(failed) => Err(failed),
            }
        }
        Err(other) => Err(other),
    }
}

pub(crate) fn ensure_private_file(file: &Path) -> io::Result<()> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true).mode(0o600);
    match options.open(file) {
        Ok(handle) => handle.set_permissions(fs::Permissions::from_mode(0o600)),
        Err(exists) if exists.kind() == ErrorKind::AlreadyExists => {
            fs::set_permissions(file, fs::Permissions::from_mode(0o600))
        }
        Err(other) => Err(other),
    }
}

pub(crate) fn write_private(target: &Path, data: &[u8]) -> io::Result<()> {
    let temp = temporary_path(target);
    let file = match create_new_private_file(&temp) {
        Ok(file) => file,
        Err(first) if first.kind() == ErrorKind::AlreadyExists => {
            let cleared = match fs::remove_file(&temp) {
                Ok(()) => true,
                Err(err) => err.kind() == ErrorKind::NotFound,
            };
            if !cleared {
                return Err(first);
            }
            create_new_private_file(&temp)?
        }
        Err(first) => return Err(first),
    };
    match write_sync_and_rename(file, &temp, target, data) {
        Ok(()) => Ok(()),
        Err(err) => {
            let _ = fs::remove_file(&temp);
            Err(err)
        }
    }
}

pub(crate) fn set_aside(target: &Path, now_iso: &str) -> io::Result<PathBuf> {
    let stamp = now_iso
        .chars()
        .map(|ch| {
            if QUARANTINE_SEPARATOR_REPLACEMENTS.contains(&ch) {
                '-'
            } else {
                ch
            }
        })
        .collect::<String>();
    let mut attempt = 0_u64;
    let candidate = loop {
        let mut renamed = target.as_os_str().to_os_string();
        if attempt == 0 {
            renamed.push(format!("{CORRUPTED_BASE}{stamp}"));
        } else {
            renamed.push(format!("{CORRUPTED_BASE}{stamp}-{attempt}"));
        }
        let renamed = PathBuf::from(renamed);
        if renamed.symlink_metadata().is_err() {
            break renamed;
        }
        attempt += 1;
    };
    fs::rename(target, &candidate)?;
    Ok(candidate)
}

fn temporary_path(target: &Path) -> PathBuf {
    let mut name = target.as_os_str().to_os_string();
    name.push(format!("{TEMPORARY_SUFFIX}{}", std::process::id()));
    PathBuf::from(name)
}

fn write_sync_and_rename(
    mut file: fs::File,
    temp: &Path,
    target: &Path,
    data: &[u8],
) -> io::Result<()> {
    file.write_all(data)?;
    file.sync_all()?;
    drop(file);
    fs::rename(temp, target)
}

#[cfg(unix)]
fn create_new_private_file(temp: &Path) -> io::Result<fs::File> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true).mode(0o600);
    let file = options.open(temp)?;
    file.set_permissions(fs::Permissions::from_mode(0o600))?;
    Ok(file)
}

#[cfg(not(unix))]
fn create_new_private_file(temp: &Path) -> io::Result<fs::File> {
    fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(temp)
}

#[cfg(test)]
mod tests {
    use super::{ensure_private_dir, ensure_private_file, set_aside, write_private};

    #[cfg(unix)]
    fn mode_of(path: &std::path::Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).expect("stat").permissions().mode() & 0o777
    }

    #[cfg(unix)]
    fn seed_with_mode(path: &std::path::Path, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("seed mode");
    }

    #[cfg(unix)]
    #[test]
    fn ensure_private_dir_creates_a_folder_only_the_owner_can_enter() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let fresh = dir.path().join("app-data");
        ensure_private_dir(&fresh).expect("folder created");
        assert_eq!(mode_of(&fresh), 0o700);
    }

    #[cfg(unix)]
    #[test]
    fn ensure_private_dir_tightens_an_existing_folder_with_other_bits() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let folder = dir.path().join("app-data");
        std::fs::create_dir(&folder).expect("seed folder");
        seed_with_mode(&folder, 0o755);
        ensure_private_dir(&folder).expect("folder tightened");
        assert_eq!(mode_of(&folder), 0o700);
    }

    #[cfg(unix)]
    #[test]
    fn ensure_private_dir_leaves_a_folder_that_is_already_owner_only_untouched() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let folder = dir.path().join("app-data");
        std::fs::create_dir(&folder).expect("seed folder");
        seed_with_mode(&folder, 0o500);
        ensure_private_dir(&folder).expect("folder already private");
        assert_eq!(mode_of(&folder), 0o500);
    }

    #[cfg(unix)]
    #[test]
    fn ensure_private_file_creates_an_empty_owner_only_file() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let file = dir.path().join("history.db");
        ensure_private_file(&file).expect("file created");
        assert_eq!(std::fs::read(&file).expect("read"), b"");
        assert_eq!(mode_of(&file), 0o600);
    }

    #[cfg(unix)]
    #[test]
    fn ensure_private_file_tightens_an_existing_file_and_keeps_its_bytes() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let file = dir.path().join("history.db");
        std::fs::write(&file, b"payload").expect("seed");
        seed_with_mode(&file, 0o644);
        ensure_private_file(&file).expect("file tightened");
        assert_eq!(std::fs::read(&file).expect("read"), b"payload");
        assert_eq!(mode_of(&file), 0o600);
    }

    fn entries_with(dir: &std::path::Path, needle: &str) -> Vec<String> {
        std::fs::read_dir(dir)
            .expect("dir")
            .map_while(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains(needle))
            .collect()
    }

    #[test]
    fn write_private_lands_an_owner_only_file_with_no_temp_leftover() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let target = dir.path().join("settings.json");
        write_private(&target, b"payload").expect("write");
        assert_eq!(std::fs::read(&target).expect("read"), b"payload");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&target)
                    .expect("stat")
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }
        let leftovers = entries_with(dir.path(), ".tmp-");
        assert!(leftovers.is_empty(), "temp leftovers: {leftovers:?}");
    }

    #[test]
    fn write_private_replaces_a_leftover_temporary_from_this_process() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let target = dir.path().join("settings.json");
        let leftover = dir
            .path()
            .join(format!("settings.json.tmp-{}", std::process::id()));
        std::fs::write(&leftover, "stale").expect("leftover");
        write_private(&target, b"fresh").expect("save succeeds");
        assert_eq!(std::fs::read(&target).expect("read"), b"fresh");
        assert!(!leftover.exists());
    }

    #[test]
    fn set_aside_renames_the_damaged_file_to_a_free_name() {
        let dir = tempfile::tempdir().expect("tmpdir");
        let target = dir.path().join("settings.json");
        std::fs::write(&target, "{ broken").expect("seed");
        let first = set_aside(&target, "2023-11-14T22:13:20.000Z").expect("set aside");
        assert_eq!(
            first.file_name().and_then(std::ffi::OsStr::to_str),
            Some("settings.json.corrupted-2023-11-14T22-13-20-000Z")
        );
        assert_eq!(std::fs::read_to_string(&first).expect("kept"), "{ broken");
        std::fs::write(&target, "{ again").expect("seed again");
        let second = set_aside(&target, "2023-11-14T22:13:20.000Z").expect("second name");
        assert!(second.to_string_lossy().ends_with("-1"));
    }
}
