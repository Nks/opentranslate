use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;
use std::process::Command;
use std::sync::atomic::AtomicU32;
use std::sync::atomic::Ordering;

static TEMP_COUNTER: AtomicU32 = AtomicU32::new(0);

fn profile_dir() -> PathBuf {
    let test_exe = env::current_exe().expect("test executable path");
    for ancestor in test_exe.ancestors() {
        let name = ancestor.file_name().and_then(|name| name.to_str());
        if matches!(name, Some("debug" | "release")) {
            return ancestor.to_path_buf();
        }
    }
    panic!("no debug/release directory above {}", test_exe.display());
}

fn static_library_path() -> PathBuf {
    let library = profile_dir().join("libopentranslate_ffi.a");
    let status = Command::new(env!("CARGO"))
        .args(["build", "-p", "opentranslate-ffi"])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .status()
        .expect("cargo build for the staticlib");
    assert!(status.success(), "the library build failed");
    assert!(
        library.exists(),
        "staticlib missing at {}",
        library.display()
    );
    library
}

#[test]
fn swift_bindings_declare_the_object_methods_and_the_error_enum() {
    let library = static_library_path();
    let out_dir = env::temp_dir().join(format!(
        "translator-rn-ffi-swift-{}-{}",
        process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::SeqCst)
    ));

    let status = Command::new(env!("CARGO_BIN_EXE_uniffi-bindgen"))
        .arg("generate")
        .args(["--language", "swift"])
        .args(["--out-dir", out_dir.to_str().expect("temp out dir")])
        .arg("--no-format")
        .arg(&library)
        .status()
        .expect("uniffi-bindgen runs");
    assert!(status.success(), "uniffi-bindgen failed");

    let mut generated = String::new();
    let mut swift_files: Vec<String> = Vec::new();
    for entry in fs::read_dir(&out_dir).expect("generated files") {
        let path = entry.expect("dir entry").path();
        if path.extension().is_some_and(|ext| ext == "swift") {
            swift_files.push(
                path.file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or_default()
                    .to_owned(),
            );
            generated.push_str(&fs::read_to_string(&path).expect("generated swift"));
        }
    }
    let _ = fs::remove_dir_all(&out_dir);

    assert!(!swift_files.is_empty(), "no swift files were generated");
    assert!(
        generated.contains("class CoreObject"),
        "the object is missing"
    );
    assert!(
        generated.contains("func settingsGet"),
        "settingsGet is missing"
    );
    assert!(
        generated.contains("func providerSwitch"),
        "providerSwitch is missing"
    );
    assert!(
        generated.contains("func translateCancel"),
        "translateCancel is missing"
    );
    assert!(
        generated.contains("func appGetVersion"),
        "appGetVersion is missing"
    );
    assert!(
        generated.contains("func appGetPlatform"),
        "appGetPlatform is missing"
    );
    assert!(
        !generated.contains("func version("),
        "the retired version export must not be generated"
    );
    assert!(
        !generated.contains("newWithTestVault"),
        "the test-vault constructor must be absent from a build without the feature"
    );
    assert!(generated.contains("enum CoreError"), "CoreError is missing");
    assert!(
        generated.contains("protocol CoreEvents"),
        "CoreEvents is missing"
    );
    assert!(
        generated.contains("struct SettingsSnapshot"),
        "SettingsSnapshot is missing"
    );
    assert!(
        generated.contains("func documentTranslate"),
        "documentTranslate is missing"
    );
    assert!(
        generated.contains("func documentRevealTarget"),
        "documentRevealTarget is missing"
    );
    assert!(
        generated.contains("struct DocumentStatus"),
        "DocumentStatus is missing"
    );
    assert!(
        generated.contains("enum DocumentSourceLanguage"),
        "DocumentSourceLanguage is missing"
    );
    assert!(
        !generated.contains("DocumentAutoLanguage"),
        "the empty-payload document language record must not reach Swift"
    );
    assert!(
        generated.contains("func parseQuickTranslateShortcut"),
        "parseQuickTranslateShortcut is missing"
    );
    assert!(
        generated.contains("struct ParsedShortcut"),
        "ParsedShortcut is missing"
    );
}
