use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::lines::{
    INVALID_LINE_MESSAGE, field, plain_error, read_boolean, read_number, read_string,
};
use crate::session::Session;

const DOCS_PATH_PREFIX: &str = "docs/";
const FILE_WRITE_FAILED_PREFIX: &str = "oracle: file write failed";

enum FileShape {
    Text(String),
    Sparse(u64),
    Directory,
    Symlink(String),
}

impl Session {
    pub(crate) fn handle_document_file(
        &self,
        id: Option<&Value>,
        request: &Value,
    ) -> Option<String> {
        let Some(path) =
            read_string(field(request, "path")).filter(|candidate| is_docs_relative(candidate))
        else {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        };
        let Some(shape) = read_shape(request) else {
            return Some(plain_error(id, INVALID_LINE_MESSAGE));
        };
        let data_root = self.data_root();
        let target = join_data_relative(data_root, path);
        match write_shape(data_root, &target, &shape) {
            Ok(()) => None,
            Err(failure) => Some(plain_error(
                id,
                &format!("{FILE_WRITE_FAILED_PREFIX}: {failure}"),
            )),
        }
    }
}

fn is_docs_relative(candidate: &str) -> bool {
    candidate.len() > DOCS_PATH_PREFIX.len()
        && candidate.starts_with(DOCS_PATH_PREFIX)
        && !candidate.contains('\u{0}')
        && !candidate.split('/').any(|segment| segment == "..")
}

fn read_shape(request: &Value) -> Option<FileShape> {
    let text_field = field(request, "text");
    let size_field = field(request, "size");
    let dir_field = field(request, "dir");
    let symlink_field = field(request, "symlink");
    let given = [text_field, size_field, dir_field, symlink_field]
        .iter()
        .filter(|value| value.is_some())
        .count();
    if given != 1 {
        return None;
    }
    if let Some(value) = text_field {
        return read_string(Some(value)).map(|text| FileShape::Text(text.to_owned()));
    }
    if let Some(value) = size_field {
        return read_number(Some(value)).and_then(sparse_shape);
    }
    if let Some(value) = dir_field {
        return (read_boolean(Some(value)) == Some(true)).then_some(FileShape::Directory);
    }
    let target = read_string(field(request, "symlink"))?;
    is_docs_relative(target).then(|| FileShape::Symlink(target.to_owned()))
}

fn write_shape(data_root: &Path, target: &Path, shape: &FileShape) -> Result<(), String> {
    match shape {
        FileShape::Directory => std::fs::create_dir_all(target).map_err(|error| error.to_string()),
        FileShape::Text(text) => {
            prepare_parent(target)?;
            std::fs::write(target, text.as_bytes()).map_err(|error| error.to_string())
        }
        FileShape::Sparse(size) => {
            prepare_parent(target)?;
            let file = std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .open(target)
                .map_err(|error| error.to_string())?;
            file.set_len(*size).map_err(|error| error.to_string())
        }
        FileShape::Symlink(link_target) => {
            prepare_parent(target)?;
            std::os::unix::fs::symlink(join_data_relative(data_root, link_target), target)
                .map_err(|error| error.to_string())
        }
    }
}

fn join_data_relative(data_root: &Path, candidate: &str) -> PathBuf {
    let mut path = data_root.to_path_buf();
    for segment in candidate.split('/') {
        if !segment.is_empty() && segment != "." {
            path.push(segment);
        }
    }
    path
}

fn prepare_parent(target: &Path) -> Result<(), String> {
    match target.parent() {
        Some(parent) => std::fs::create_dir_all(parent).map_err(|error| error.to_string()),
        None => Ok(()),
    }
}

#[allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn sparse_shape(size: f64) -> Option<FileShape> {
    if size.fract() != 0.0 || size < 0.0 || size > u64::MAX as f64 {
        return None;
    }
    Some(FileShape::Sparse(size as u64))
}
