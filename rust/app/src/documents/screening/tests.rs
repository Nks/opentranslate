use std::fs;
use std::os::unix::fs::symlink;
use std::process::Command;

use tempfile::TempDir;

use super::{
    BoundedRead, MAX_DOCUMENT_UPLOAD_BYTES, inspect_source_document, load_source_document,
    read_at_most,
};
use crate::error::{CoreError, ErrorCategory};

fn formats() -> Vec<String> {
    [".txt", ".pdf"].map(String::from).to_vec()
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

fn message(error: &CoreError) -> &str {
    error.parts().message.as_str()
}

fn make_sparse(path: &str, bytes: u64) {
    fs::write(path, "").expect("create sparse file");
    let file = fs::OpenOptions::new()
        .write(true)
        .open(path)
        .expect("open for set_len");
    file.set_len(bytes).expect("set_len");
}

#[test]
fn inspect_resolves_regular_file_to_real_path_name_and_extension() {
    let dir = TempDir::new().expect("temp dir");
    let file_path = path_in(&dir, "Report.PDF");
    fs::write(&file_path, "pdf-bytes").expect("write");

    let document = inspect_source_document(&file_path, &formats()).expect("inspect");

    assert_eq!(document.path, file_path);
    assert_eq!(document.file_name, "Report.PDF");
    assert_eq!(document.extension, ".pdf");
}

#[test]
fn inspect_rejects_network_paths() {
    let error = inspect_source_document("//attacker/share/notes.txt", &formats())
        .expect_err("network path");
    assert_eq!(error.category(), ErrorCategory::UnsupportedDocumentType);
    assert!(message(&error).contains("network"));
}

#[test]
fn inspect_rejects_backslash_paths_as_relative() {
    let error = inspect_source_document("\\\\attacker\\share\\notes.txt", &formats())
        .expect_err("relative path");
    assert_eq!(error.category(), ErrorCategory::InternalAppError);
    assert!(message(&error).contains("absolute"));
}

#[test]
fn inspect_rejects_relative_and_missing_paths_without_echoing_them() {
    let dir = TempDir::new().expect("temp dir");

    let relative = inspect_source_document("docs/report.pdf", &formats()).expect_err("relative");
    assert_eq!(relative.category(), ErrorCategory::InternalAppError);
    assert!(message(&relative).contains("absolute"));

    let missing = inspect_source_document(&path_in(&dir, "secret-name.pdf"), &formats())
        .expect_err("missing");
    assert_eq!(missing.category(), ErrorCategory::InternalAppError);
    assert!(!message(&missing).contains("secret-name"));
    assert!(!message(&missing).contains(&real_dir(&dir)));
}

#[test]
fn inspect_rejects_directories_fifos_and_character_devices_without_blocking() {
    let dir = TempDir::new().expect("temp dir");
    let folder = path_in(&dir, "folder.pdf");
    fs::create_dir(&folder).expect("create dir");
    let fifo = path_in(&dir, "pipe.txt");
    let fifo_status = Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("mkfifo available");
    assert!(fifo_status.success(), "mkfifo exited {fifo_status}");

    for candidate in [folder.as_str(), fifo.as_str(), "/dev/null"] {
        let error = inspect_source_document(candidate, &formats()).expect_err("non-regular");
        assert_eq!(
            error.category(),
            ErrorCategory::UnsupportedDocumentType,
            "{candidate}"
        );
        assert!(message(&error).contains("regular file"), "{candidate}");
    }
}

#[test]
fn inspect_rejects_empty_files() {
    let dir = TempDir::new().expect("temp dir");
    let file_path = path_in(&dir, "empty.txt");
    fs::write(&file_path, "").expect("write");

    let error = inspect_source_document(&file_path, &formats()).expect_err("empty");

    assert_eq!(error.category(), ErrorCategory::UnsupportedDocumentType);
    assert!(message(&error).contains("empty"));
}

#[test]
fn inspect_rejects_above_the_limit_and_accepts_exactly_at_it() {
    let dir = TempDir::new().expect("temp dir");
    let over = path_in(&dir, "huge.txt");
    let limit = path_in(&dir, "limit.txt");
    make_sparse(&over, MAX_DOCUMENT_UPLOAD_BYTES + 1);
    make_sparse(&limit, MAX_DOCUMENT_UPLOAD_BYTES);

    let error = inspect_source_document(&over, &formats()).expect_err("over limit");
    assert_eq!(error.category(), ErrorCategory::UnsupportedDocumentType);
    assert!(message(&error).contains("50 MiB"));

    inspect_source_document(&limit, &formats()).expect("at limit");
}

#[test]
fn inspect_rejects_unlisted_extension_and_names_the_formats() {
    let dir = TempDir::new().expect("temp dir");
    let file_path = path_in(&dir, "slides.pptx");
    fs::write(&file_path, "x").expect("write");

    let error = inspect_source_document(&file_path, &formats()).expect_err("unlisted");

    assert_eq!(error.category(), ErrorCategory::UnsupportedDocumentType);
    assert!(message(&error).contains(
        "document: unsupported file type \".pptx\" \u{2014} Supported formats: .txt, .pdf"
    ));
}

#[test]
fn inspect_follows_a_symlink_and_validates_the_real_target() {
    let dir = TempDir::new().expect("temp dir");
    let target = path_in(&dir, "notes");
    fs::write(&target, "no extension").expect("write target");
    let link = path_in(&dir, "notes.pdf");
    symlink(&target, &link).expect("symlink");

    let error = inspect_source_document(&link, &formats()).expect_err("extension-less target");

    assert_eq!(error.category(), ErrorCategory::UnsupportedDocumentType);
    assert!(message(&error).contains("without extension"));
}

#[test]
fn inspect_reads_the_extension_like_std_path() {
    let dir = TempDir::new().expect("temp dir");
    let archive = path_in(&dir, "a.tar.gz");
    fs::write(&archive, "content").expect("write archive");

    let document = inspect_source_document(&archive, &[".gz".to_owned()]).expect("gz gate");
    assert_eq!(document.extension, ".gz");
    assert_eq!(document.file_name, "a.tar.gz");

    for name in [".bashrc", "file.", "noext", "report. pdf"] {
        let file_path = path_in(&dir, name);
        fs::write(&file_path, "content").expect("write");
        let error = inspect_source_document(&file_path, &[".gz".to_owned()])
            .expect_err("extension-less name");
        assert!(message(&error).contains("without extension"), "{name}");
    }
}

#[test]
fn load_reads_validated_bytes_from_the_checked_handle() {
    let dir = TempDir::new().expect("temp dir");
    let file_path = path_in(&dir, "a.txt");
    fs::write(&file_path, [7u8, 8, 9]).expect("write");

    let loaded = load_source_document(&file_path, &formats()).expect("load");

    assert_eq!(loaded.document.file_name, "a.txt");
    assert_eq!(loaded.content, vec![7, 8, 9]);
}

#[test]
fn load_validates_the_extension_before_reading() {
    let dir = TempDir::new().expect("temp dir");
    let file_path = path_in(&dir, "a.bin");
    fs::write(&file_path, "x").expect("write");

    let error = load_source_document(&file_path, &formats()).expect_err("unlisted");

    assert_eq!(error.category(), ErrorCategory::UnsupportedDocumentType);
}

#[test]
fn load_rejects_a_file_that_grew_past_the_limit_after_inspect() {
    let dir = TempDir::new().expect("temp dir");
    let file_path = path_in(&dir, "grows.txt");
    make_sparse(&file_path, MAX_DOCUMENT_UPLOAD_BYTES);
    inspect_source_document(&file_path, &formats()).expect("inspect at limit");

    make_sparse(&file_path, MAX_DOCUMENT_UPLOAD_BYTES + 1);
    let error = load_source_document(&file_path, &formats()).expect_err("grew past limit");

    assert_eq!(error.category(), ErrorCategory::UnsupportedDocumentType);
    assert!(message(&error).contains("50 MiB"));
}

#[test]
fn read_at_most_stops_at_cap_plus_one() {
    let dir = TempDir::new().expect("temp dir");
    let file_path = path_in(&dir, "grows.txt");
    fs::write(&file_path, "0123456789").expect("write");
    let mut handle = fs::File::open(&file_path).expect("open");

    let read = read_at_most(&mut handle, 4).expect("read");

    assert!(matches!(read, BoundedRead::TooLarge));
}

#[test]
fn read_at_most_returns_whole_content_within_the_cap() {
    let dir = TempDir::new().expect("temp dir");
    let file_path = path_in(&dir, "grows.txt");
    fs::write(&file_path, "0123").expect("write");
    let mut handle = fs::File::open(&file_path).expect("open");

    let read = read_at_most(&mut handle, 4).expect("read");

    match read {
        BoundedRead::Complete(content) => assert_eq!(content, b"0123".as_slice()),
        BoundedRead::TooLarge => panic!("expected complete read"),
    }
}
