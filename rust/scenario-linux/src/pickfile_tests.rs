use super::{fixture_is_safe, stage_fixture};
use std::os::unix::fs::PermissionsExt;

#[test]
fn fixture_names_reject_paths_and_hidden_names() {
    assert!(fixture_is_safe("not-json.json"));
    assert!(!fixture_is_safe(""));
    assert!(!fixture_is_safe("../secret"));
    assert!(!fixture_is_safe("a/b.json"));
    assert!(!fixture_is_safe(".hidden"));
}

fn scratch_base(label: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let base = std::env::temp_dir().join(format!(
        "translator-rn-scenlinux11-pickfile-{label}-{}-{nanos}",
        std::process::id()
    ));
    crate::rundir::create_private_dir(&base).expect("base dir");
    base
}

fn mode_of(path: &std::path::Path) -> u32 {
    std::fs::metadata(path)
        .expect("metadata")
        .permissions()
        .mode()
        & 0o777
}

#[test]
fn stage_fixture_copies_the_source_and_is_idempotent() {
    let base = scratch_base("copy");
    let source = base.join("src");
    let stage = base.join("stage");
    crate::rundir::create_private_dir(&source).expect("source dir");
    std::fs::write(source.join("probe.json"), b"{ not json").expect("source file");
    let first = stage_fixture(&source, &stage, "probe.json").expect("staged");
    assert!(std::path::Path::new(&first).exists());
    let second = stage_fixture(&source, &stage, "probe.json").expect("staged again");
    assert_eq!(first, second);
    assert_eq!(mode_of(std::path::Path::new(&first)), 0o600);
    assert_eq!(mode_of(&stage), 0o700);
    std::fs::remove_dir_all(&base).expect("cleanup");
}

#[test]
fn stage_fixture_copies_a_directory_fixture_and_keeps_the_name_missing() {
    let base = scratch_base("tree");
    let source = base.join("src");
    let stage = base.join("stage");
    crate::rundir::create_private_dir(&source).expect("source dir");
    let nested = source.join("a-directory");
    crate::rundir::create_private_dir(&nested).expect("nested dir");
    std::fs::write(nested.join("placeholder.txt"), b"placeholder").expect("inner file");
    let staged = stage_fixture(&source, &stage, "a-directory").expect("staged dir");
    let staged_path = std::path::Path::new(&staged);
    assert!(staged_path.join("placeholder.txt").is_file());
    assert_eq!(mode_of(staged_path), 0o700);
    assert_eq!(mode_of(&staged_path.join("placeholder.txt")), 0o600);
    let missing = stage_fixture(&source, &stage, "gone.txt").expect("missing path");
    assert_eq!(missing, stage.join("gone.txt").to_string_lossy());
    assert!(!std::path::Path::new(&missing).exists());
    std::fs::remove_dir_all(&base).expect("cleanup");
}

#[test]
fn unsafe_names_are_refused_before_any_stage_touch() {
    let base = scratch_base("unsafe");
    let stage = base.join("stage");
    let error = stage_fixture(&base, &stage, "notes.txt/..").expect_err("path refused");
    assert!(error.contains("unsafe fixture"), "{error}");
    std::fs::remove_dir_all(&base).expect("cleanup");
}

#[test]
fn a_loose_mode_stage_dir_is_refused() {
    let base = scratch_base("loose");
    let source = base.join("src");
    let stage = base.join("stage");
    crate::rundir::create_private_dir(&source).expect("source dir");
    std::fs::write(source.join("probe.json"), b"{}").expect("source file");
    std::fs::create_dir(&stage).expect("stage dir");
    std::fs::set_permissions(&stage, std::fs::Permissions::from_mode(0o755)).expect("loosen stage");
    let error = stage_fixture(&source, &stage, "probe.json").expect_err("loose stage refused");
    assert!(error.contains("stage dir"), "{error}");
    std::fs::remove_dir_all(&base).expect("cleanup");
}

#[test]
fn a_symlinked_stage_dir_is_refused() {
    let base = scratch_base("stagelink");
    let source = base.join("src");
    crate::rundir::create_private_dir(&source).expect("source dir");
    std::fs::write(source.join("probe.json"), b"{}").expect("source file");
    let real_stage = base.join("real-stage");
    crate::rundir::create_private_dir(&real_stage).expect("real stage dir");
    let stage = base.join("stage");
    std::os::unix::fs::symlink(&real_stage, &stage).expect("stage symlink");
    let error = stage_fixture(&source, &stage, "probe.json").expect_err("symlinked stage refused");
    assert!(
        error.contains("stage dir") && error.contains("symlink"),
        "{error}"
    );
    std::fs::remove_dir_all(&base).expect("cleanup");
}

#[test]
fn a_symlinked_staged_path_is_refused() {
    let base = scratch_base("stagedlink");
    let source = base.join("src");
    let stage = base.join("stage");
    crate::rundir::create_private_dir(&source).expect("source dir");
    crate::rundir::create_private_dir(&stage).expect("stage dir");
    std::fs::write(source.join("probe.json"), b"{}").expect("source file");
    let outside = base.join("outside.txt");
    std::fs::write(&outside, b"outside contents").expect("outside file");
    let staged = stage.join("probe.json");
    std::os::unix::fs::symlink(&outside, &staged).expect("staged symlink");
    let error = stage_fixture(&source, &stage, "probe.json").expect_err("staged symlink refused");
    assert!(
        error.contains("symlink") && error.contains("probe.json"),
        "{error}"
    );
    assert!(
        !error.contains(base.to_string_lossy().as_ref()),
        "error must not leak the path: {error}"
    );
    assert_eq!(
        std::fs::read_to_string(&outside).expect("outside readable"),
        "outside contents",
        "the symlink target must not be written through"
    );
    std::fs::remove_dir_all(&base).expect("cleanup");
}

#[test]
fn a_symlinked_source_fixture_is_refused() {
    let base = scratch_base("srclink");
    let source = base.join("src");
    let stage = base.join("stage");
    crate::rundir::create_private_dir(&source).expect("source dir");
    std::fs::write(base.join("outside.txt"), b"outside contents").expect("outside file");
    std::os::unix::fs::symlink(base.join("outside.txt"), source.join("probe.json"))
        .expect("file symlink");
    let error = stage_fixture(&source, &stage, "probe.json").expect_err("symlinked file refused");
    assert!(
        error.contains("symlink") && error.contains("probe.json"),
        "{error}"
    );
    assert!(
        !error.contains(base.to_string_lossy().as_ref()),
        "error must not leak the path: {error}"
    );
    let outside_dir = base.join("outside-dir");
    crate::rundir::create_private_dir(&outside_dir).expect("outside dir");
    std::os::unix::fs::symlink(&outside_dir, source.join("a-directory")).expect("dir symlink");
    let dir_error =
        stage_fixture(&source, &stage, "a-directory").expect_err("symlinked dir refused");
    assert!(dir_error.contains("symlink"), "{dir_error}");
    assert!(
        !std::path::Path::new(&stage.join("probe.json")).exists(),
        "a refused symlink must not be staged"
    );
    std::fs::remove_dir_all(&base).expect("cleanup");
}

#[test]
fn a_symlink_inside_a_directory_fixture_is_refused() {
    let base = scratch_base("symlink");
    let source = base.join("src");
    let stage = base.join("stage");
    crate::rundir::create_private_dir(&source).expect("source dir");
    let nested = source.join("a-directory");
    crate::rundir::create_private_dir(&nested).expect("nested dir");
    std::fs::write(nested.join("real.txt"), b"real").expect("real file");
    std::os::unix::fs::symlink(nested.join("real.txt"), nested.join("link.txt")).expect("symlink");
    let error = stage_fixture(&source, &stage, "a-directory").expect_err("symlink refused");
    assert!(error.contains("symlink"), "{error}");
    std::fs::remove_dir_all(&base).expect("cleanup");
}

#[test]
fn staging_errors_name_the_fixture_without_a_source_path() {
    let base = scratch_base("quiet");
    let source = base.join("src");
    let stage = base.join("stage");
    crate::rundir::create_private_dir(&source).expect("source dir");
    let mut deep = source.join("deep");
    crate::rundir::create_private_dir(&deep).expect("fixture dir");
    for _ in 0..12 {
        deep = deep.join("next");
        crate::rundir::create_private_dir(&deep).expect("nested dir");
    }
    let error = stage_fixture(&source, &stage, "deep").expect_err("too deep refused");
    assert!(error.contains("deep"), "{error}");
    assert!(!error.contains(base.to_string_lossy().as_ref()), "{error}");
    std::fs::remove_dir_all(&base).expect("cleanup");
}
