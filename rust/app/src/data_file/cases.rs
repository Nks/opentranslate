#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;

use super::{ensure_private_dir, ensure_private_file};

fn mode_of(path: &std::path::Path) -> u32 {
    std::fs::metadata(path).expect("stat").permissions().mode() & 0o777
}

fn seed_with_mode(path: &std::path::Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).expect("seed mode");
}

#[test]
fn ensure_private_dir_creates_a_folder_only_the_owner_can_enter() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let fresh = dir.path().join("app-data");
    ensure_private_dir(&fresh).expect("folder created");
    assert_eq!(mode_of(&fresh), 0o700);
}

#[test]
fn ensure_private_dir_tightens_an_existing_folder_with_other_bits() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let folder = dir.path().join("app-data");
    std::fs::create_dir(&folder).expect("seed folder");
    seed_with_mode(&folder, 0o755);
    ensure_private_dir(&folder).expect("folder tightened");
    assert_eq!(mode_of(&folder), 0o700);
}

#[test]
fn ensure_private_dir_leaves_a_folder_that_is_already_owner_only_untouched() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let folder = dir.path().join("app-data");
    std::fs::create_dir(&folder).expect("seed folder");
    seed_with_mode(&folder, 0o500);
    ensure_private_dir(&folder).expect("folder already private");
    assert_eq!(mode_of(&folder), 0o500);
}

#[test]
fn ensure_private_file_creates_an_empty_owner_only_file() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let file = dir.path().join("history.db");
    ensure_private_file(&file).expect("file created");
    assert_eq!(std::fs::read(&file).expect("read"), b"");
    assert_eq!(mode_of(&file), 0o600);
}

#[test]
fn ensure_private_file_leaves_an_existing_owner_only_file_untouched() {
    let dir = tempfile::tempdir().expect("tmpdir");
    let file = dir.path().join("history.db");
    std::fs::write(&file, b"payload").expect("seed");
    seed_with_mode(&file, 0o400);
    ensure_private_file(&file).expect("file already private");
    assert_eq!(mode_of(&file), 0o400);
    assert_eq!(std::fs::read(&file).expect("read"), b"payload");
}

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
