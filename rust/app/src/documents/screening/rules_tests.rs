use super::{
    OpenedFileIdentity, PathIdentity, SourceDocument, assert_same_opened_file,
    assert_supported_extension,
};
use crate::error::{CoreError, ErrorCategory};

fn message(error: &CoreError) -> &str {
    error.parts().message.as_str()
}

fn listed(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn document_with(extension: &str) -> SourceDocument {
    SourceDocument {
        path: "/docs/report.pdf".to_owned(),
        file_name: "report.pdf".to_owned(),
        extension: extension.to_owned(),
        size_bytes: 10,
    }
}

#[test]
fn identity_accepts_the_handle_matching_the_path() {
    let opened = OpenedFileIdentity { dev: 7, ino: 42 };
    let at_path = PathIdentity {
        dev: 7,
        ino: 42,
        is_symlink: false,
    };

    assert_same_opened_file(&opened, &at_path).expect("same file");
}

#[test]
fn identity_refuses_symlinks_inode_changes_and_other_devices() {
    let opened = OpenedFileIdentity { dev: 7, ino: 42 };

    for at_path in [
        PathIdentity {
            dev: 7,
            ino: 42,
            is_symlink: true,
        },
        PathIdentity {
            dev: 7,
            ino: 43,
            is_symlink: false,
        },
        PathIdentity {
            dev: 8,
            ino: 42,
            is_symlink: false,
        },
    ] {
        let error = assert_same_opened_file(&opened, &at_path).expect_err("identity mismatch");
        assert_eq!(error.category(), ErrorCategory::InternalAppError);
        assert!(message(&error).contains("changed"));
    }
}

#[test]
fn extension_gate_accepts_listed_extensions() {
    assert_supported_extension(&document_with(".pdf"), &listed(&[".txt", ".pdf"]))
        .expect("listed extension");
}

#[test]
fn extension_gate_labels_unlisted_rejections() {
    let unlisted = assert_supported_extension(&document_with(".pdf"), &listed(&[".txt", ".docx"]))
        .expect_err("unlisted extension");
    assert_eq!(unlisted.category(), ErrorCategory::UnsupportedDocumentType);
    assert!(message(&unlisted).contains(
        "document: unsupported file type \".pdf\" \u{2014} Supported formats: .txt, .docx"
    ));
}

#[test]
fn extension_gate_labels_missing_extensions() {
    let missing =
        assert_supported_extension(&document_with(""), &listed(&[".txt"])).expect_err("no ext");
    assert!(message(&missing).contains(
        "document: unsupported file type without extension \u{2014} Supported formats: .txt"
    ));
}
