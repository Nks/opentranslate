use std::fs::{self, OpenOptions};
use std::io::{self, Write};

use crate::deps::IdSource;
use crate::error::{CoreError, ErrorParts};

const SAVE_FAILURE_APP_TEXT: &str = "document: could not save the translated file () \
                                     \u{2014} Check that the folder is writable and has free space.";

const ERRNO_NAMES: [(&str, i32); 15] = [
    ("EISDIR", libc::EISDIR),
    ("EACCES", libc::EACCES),
    ("ENOSPC", libc::ENOSPC),
    ("EEXIST", libc::EEXIST),
    ("ENOENT", libc::ENOENT),
    ("ENOTDIR", libc::ENOTDIR),
    ("EROFS", libc::EROFS),
    ("EPERM", libc::EPERM),
    ("EXDEV", libc::EXDEV),
    ("EDQUOT", libc::EDQUOT),
    ("EIO", libc::EIO),
    ("ENAMETOOLONG", libc::ENAMETOOLONG),
    ("ELOOP", libc::ELOOP),
    ("EBUSY", libc::EBUSY),
    ("EMFILE", libc::EMFILE),
];

pub(crate) fn write_document_atomically(
    output_path: &str,
    content: &[u8],
    ids: &dyn IdSource,
) -> Result<(), CoreError> {
    let partial_path = format!("{output_path}.{}.partial", ids.uuid_v4());
    save_partial_then_rename(&partial_path, output_path, content)
        .inspect_err(|_| remove_partial(&partial_path))
        .map_err(|failure| could_not_save(&failure))
}

fn save_partial_then_rename(
    partial_path: &str,
    output_path: &str,
    content: &[u8],
) -> io::Result<()> {
    let mut partial = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(partial_path)?;
    partial.write_all(content)?;
    drop(partial);
    fs::rename(partial_path, output_path)
}

fn remove_partial(partial_path: &str) {
    let _ = fs::remove_file(partial_path);
}

fn could_not_save(failure: &io::Error) -> CoreError {
    let code = errno_name(failure);
    let message = format!(
        "document: could not save the translated file ({code}) \
         \u{2014} Check that the folder is writable and has free space."
    );
    CoreError::InternalAppError(ErrorParts::with_detail(
        "AppError",
        &message,
        SAVE_FAILURE_APP_TEXT,
        code,
    ))
}

fn errno_name(failure: &io::Error) -> &'static str {
    failure
        .raw_os_error()
        .and_then(|raw| {
            ERRNO_NAMES
                .iter()
                .find(|(_, code)| *code == raw)
                .map(|(name, _)| *name)
        })
        .unwrap_or("unknown")
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::io;
    use std::path::Path;

    use tempfile::TempDir;

    use super::{errno_name, write_document_atomically};
    use crate::deps::IdSource;
    use crate::error::{CoreError, ErrorCategory};

    struct FixedIds {
        uuid: String,
    }

    impl FixedIds {
        fn new(uuid: &str) -> Self {
            Self {
                uuid: uuid.to_owned(),
            }
        }
    }

    impl IdSource for FixedIds {
        fn uuid_v4(&self) -> String {
            self.uuid.clone()
        }
    }

    fn fixed_ids() -> FixedIds {
        FixedIds::new("11111111-1111-4111-8111-111111111111")
    }

    fn real_dir(dir: &TempDir) -> String {
        fs::canonicalize(dir.path())
            .expect("canonical temp dir")
            .to_string_lossy()
            .into_owned()
    }

    fn path_in(dir: &TempDir, name: &str) -> String {
        format!("{}/{}", real_dir(dir), name)
    }

    fn entry_names(dir: &TempDir) -> Vec<String> {
        fs::read_dir(dir.path())
            .expect("read dir")
            .map(|entry| {
                entry
                    .expect("dir entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect()
    }

    fn message(error: &CoreError) -> &str {
        error.parts().message.as_str()
    }

    #[test]
    fn writes_the_bytes_unmodified_and_leaves_no_partial_file() {
        let dir = TempDir::new().expect("temp dir");
        let output_path = path_in(&dir, "report.ru.translated.pdf");

        write_document_atomically(&output_path, &[0, 255, 10, 13, 0], &fixed_ids()).expect("write");

        assert_eq!(
            fs::read(&output_path).expect("read"),
            vec![0, 255, 10, 13, 0]
        );
        assert_eq!(entry_names(&dir), vec!["report.ru.translated.pdf"]);
    }

    #[test]
    fn replaces_a_previous_translation() {
        let dir = TempDir::new().expect("temp dir");
        let output_path = path_in(&dir, "report.ru.translated.txt");
        fs::write(&output_path, "old").expect("write old");

        write_document_atomically(&output_path, b"new", &fixed_ids()).expect("write");

        assert_eq!(fs::read_to_string(&output_path).expect("read"), "new");
    }

    #[test]
    fn replaces_a_symlink_at_the_output_path_without_writing_through_it() {
        let dir = TempDir::new().expect("temp dir");
        let victim = path_in(&dir, "victim.txt");
        let output_path = path_in(&dir, "report.ru.translated.txt");
        fs::write(&victim, "keep me").expect("write victim");
        std::os::unix::fs::symlink(&victim, &output_path).expect("symlink");

        write_document_atomically(&output_path, b"translated", &fixed_ids()).expect("write");

        assert_eq!(fs::read_to_string(&victim).expect("victim"), "keep me");
        assert_eq!(
            fs::read_to_string(&output_path).expect("output"),
            "translated"
        );
        assert!(
            !fs::symlink_metadata(&output_path)
                .expect("lstat")
                .file_type()
                .is_symlink()
        );
    }

    #[test]
    fn maps_a_directory_at_the_output_path_to_eisdir_and_cleans_the_partial() {
        let dir = TempDir::new().expect("temp dir");
        let output_path = path_in(&dir, "occupied.ru.translated.txt");
        fs::create_dir(&output_path).expect("mkdir");
        fs::write(format!("{output_path}/child"), "x").expect("write child");

        let error = write_document_atomically(&output_path, &[1], &fixed_ids())
            .expect_err("directory target");

        assert_eq!(error.category(), ErrorCategory::InternalAppError);
        assert_eq!(error.parts().detail.as_deref(), Some("EISDIR"));
        assert!(message(&error).contains("(EISDIR)"));
        assert!(
            error
                .parts()
                .app_text
                .contains("document: could not save the translated file () \u{2014}")
        );
        assert!(!message(&error).contains(&real_dir(&dir)));
        assert_eq!(entry_names(&dir), vec!["occupied.ru.translated.txt"]);
    }

    #[test]
    fn partial_name_comes_from_the_injected_id_source() {
        let dir = TempDir::new().expect("temp dir");
        let output_path = path_in(&dir, "report.ru.translated.txt");
        let taken_partial = format!("{output_path}.{}.partial", fixed_ids().uuid_v4());
        fs::write(&taken_partial, "taken").expect("take the partial name");

        let error =
            write_document_atomically(&output_path, &[1], &fixed_ids()).expect_err("EEXIST");

        assert_eq!(error.parts().detail.as_deref(), Some("EEXIST"));
        assert!(!Path::new(&taken_partial).exists());
        let leftovers = entry_names(&dir);
        assert!(leftovers.is_empty(), "leftover entries {leftovers:?}");
    }

    #[test]
    fn errno_names_come_from_libc_constants_with_an_unknown_fallback() {
        let known = errno_name(&io::Error::from_raw_os_error(libc::ENOSPC));
        assert_eq!(known, "ENOSPC");
        let unmapped = errno_name(&io::Error::from_raw_os_error(libc::ERANGE));
        assert_eq!(unmapped, "unknown");
        let synthetic = errno_name(&io::Error::other("no os code"));
        assert_eq!(synthetic, "unknown");
    }
}
