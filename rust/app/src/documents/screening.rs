use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

use crate::error::{CoreError, ErrorParts};
use crate::ported::docformats::normalize_document_extension;

use super::{node_basename, node_extname};

pub(crate) const MAX_DOCUMENT_UPLOAD_BYTES: u64 = 50 * 1024 * 1024;
const READ_CHUNK_BYTES: usize = 64 * 1024;

const NETWORK_PATH_MESSAGE: &str =
    "document: network paths are not supported \u{2014} Copy the file to a local folder.";
const PATH_NOT_ABSOLUTE_MESSAGE: &str = "document: file path must be absolute";
const COULD_NOT_OPEN_MESSAGE: &str =
    "document: file could not be opened \u{2014} Pick the file again.";
const CHANGED_WHILE_OPENING_MESSAGE: &str =
    "document: file changed while it was being opened \u{2014} Pick the file again.";
const NOT_REGULAR_MESSAGE: &str = "document: not a regular file \u{2014} Pick a document file.";
const EMPTY_MESSAGE: &str = "document: file is empty \u{2014} Pick a non-empty document.";

#[derive(Debug)]
pub(crate) struct SourceDocument {
    pub(crate) path: String,
    pub(crate) file_name: String,
    pub(crate) extension: String,
    pub(crate) size_bytes: u64,
}

#[derive(Debug)]
pub(crate) struct LoadedSourceDocument {
    pub(crate) document: SourceDocument,
    pub(crate) content: Vec<u8>,
}

pub(crate) struct OpenedFileIdentity {
    pub(crate) dev: u64,
    pub(crate) ino: u64,
}

pub(crate) struct PathIdentity {
    pub(crate) dev: u64,
    pub(crate) ino: u64,
    pub(crate) is_symlink: bool,
}

struct OpenedSource {
    handle: File,
    document: SourceDocument,
}

enum BoundedRead {
    Complete(Vec<u8>),
    TooLarge,
}

impl From<&fs::Metadata> for OpenedFileIdentity {
    fn from(metadata: &fs::Metadata) -> Self {
        Self {
            dev: metadata.dev(),
            ino: metadata.ino(),
        }
    }
}

impl From<&fs::Metadata> for PathIdentity {
    fn from(metadata: &fs::Metadata) -> Self {
        Self {
            dev: metadata.dev(),
            ino: metadata.ino(),
            is_symlink: metadata.file_type().is_symlink(),
        }
    }
}

pub(crate) fn inspect_source_document(
    file_path: &str,
    formats: &[String],
) -> Result<SourceDocument, CoreError> {
    let opened = open_source(file_path)?;
    assert_supported_extension(&opened.document, formats)?;
    Ok(opened.document)
}

pub(crate) fn load_source_document(
    file_path: &str,
    formats: &[String],
) -> Result<LoadedSourceDocument, CoreError> {
    let opened = open_source(file_path)?;
    assert_supported_extension(&opened.document, formats)?;
    let mut handle = opened.handle;
    let content = match read_at_most(&mut handle, MAX_DOCUMENT_UPLOAD_BYTES) {
        Ok(BoundedRead::Complete(content)) => content,
        Ok(BoundedRead::TooLarge) => return Err(file_is_too_large()),
        Err(_) => return Err(could_not_be_opened()),
    };
    Ok(LoadedSourceDocument {
        document: opened.document,
        content,
    })
}

pub(crate) fn assert_same_opened_file(
    opened: &OpenedFileIdentity,
    at_path: &PathIdentity,
) -> Result<(), CoreError> {
    let is_same_file =
        !at_path.is_symlink && opened.dev == at_path.dev && opened.ino == at_path.ino;
    if is_same_file {
        return Ok(());
    }
    Err(CoreError::InternalAppError(ErrorParts::app(
        "AppError",
        CHANGED_WHILE_OPENING_MESSAGE,
    )))
}

pub(crate) fn assert_supported_extension(
    document: &SourceDocument,
    formats: &[String],
) -> Result<(), CoreError> {
    if formats.contains(&document.extension) {
        return Ok(());
    }
    let label = if document.extension.is_empty() {
        "without extension".to_owned()
    } else {
        format!("\"{}\"", document.extension)
    };
    let supported = formats.join(", ");
    Err(CoreError::UnsupportedDocumentType(ErrorParts::app(
        "AppError",
        &format!("document: unsupported file type {label} \u{2014} Supported formats: {supported}"),
    )))
}

fn open_source(file_path: &str) -> Result<OpenedSource, CoreError> {
    assert_local_absolute_path(file_path)?;
    let (real_path, handle) = open_real_path(file_path).map_err(|_| could_not_be_opened())?;
    let opened = handle.metadata().map_err(|_| could_not_be_opened())?;
    let at_path = fs::symlink_metadata(&real_path).map_err(|_| could_not_be_opened())?;
    assert_same_opened_file(
        &OpenedFileIdentity::from(&opened),
        &PathIdentity::from(&at_path),
    )?;
    assert_usable_source(&opened)?;
    Ok(OpenedSource {
        handle,
        document: describe(real_path, opened.len()),
    })
}

fn assert_local_absolute_path(file_path: &str) -> Result<(), CoreError> {
    if is_network_path(file_path) {
        return Err(CoreError::UnsupportedDocumentType(ErrorParts::app(
            "AppError",
            NETWORK_PATH_MESSAGE,
        )));
    }
    if !file_path.starts_with('/') {
        return Err(CoreError::InternalAppError(ErrorParts::app(
            "AppError",
            PATH_NOT_ABSOLUTE_MESSAGE,
        )));
    }
    Ok(())
}

fn is_network_path(file_path: &str) -> bool {
    let bytes = file_path.as_bytes();
    bytes.len() >= 2 && is_path_slash(bytes[0]) && is_path_slash(bytes[1])
}

fn is_path_slash(byte: u8) -> bool {
    byte == b'/' || byte == b'\\'
}

fn open_real_path(file_path: &str) -> io::Result<(String, File)> {
    let real_path = fs::canonicalize(file_path)?
        .into_os_string()
        .into_string()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "realpath is not utf-8"))?;
    let handle = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(&real_path)?;
    Ok((real_path, handle))
}

fn assert_usable_source(stats: &fs::Metadata) -> Result<(), CoreError> {
    if !stats.is_file() {
        return Err(CoreError::UnsupportedDocumentType(ErrorParts::app(
            "AppError",
            NOT_REGULAR_MESSAGE,
        )));
    }
    if stats.len() == 0 {
        return Err(CoreError::UnsupportedDocumentType(ErrorParts::app(
            "AppError",
            EMPTY_MESSAGE,
        )));
    }
    if stats.len() > MAX_DOCUMENT_UPLOAD_BYTES {
        return Err(file_is_too_large());
    }
    Ok(())
}

fn describe(real_path: String, size_bytes: u64) -> SourceDocument {
    let file_name = node_basename(&real_path).to_owned();
    let extension = normalize_document_extension(node_extname(&real_path))
        .ok()
        .flatten()
        .unwrap_or_default();
    SourceDocument {
        path: real_path,
        file_name,
        extension,
        size_bytes,
    }
}

fn read_at_most(reader: &mut impl Read, max_bytes: u64) -> io::Result<BoundedRead> {
    let max = usize::try_from(max_bytes).unwrap_or(usize::MAX);
    let mut content: Vec<u8> = Vec::new();
    while content.len() <= max {
        let want = (max - content.len()).min(READ_CHUNK_BYTES - 1) + 1;
        let mut buffer = vec![0u8; want];
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            return Ok(BoundedRead::Complete(content));
        }
        content.extend_from_slice(&buffer[..read]);
    }
    Ok(BoundedRead::TooLarge)
}

fn could_not_be_opened() -> CoreError {
    CoreError::InternalAppError(ErrorParts::app("AppError", COULD_NOT_OPEN_MESSAGE))
}

fn file_is_too_large() -> CoreError {
    let limit_label = format!("{} MiB", MAX_DOCUMENT_UPLOAD_BYTES / (1024 * 1024));
    CoreError::UnsupportedDocumentType(ErrorParts::app(
        "AppError",
        &format!("document: file is too large \u{2014} Maximum size is {limit_label}."),
    ))
}

#[cfg(test)]
mod rules_tests;
#[cfg(test)]
mod tests;
