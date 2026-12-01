use std::cmp::Ordering;
use std::fs;
use std::io;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use aws_lc_rs::digest::{self, SHA256};
use opentranslate_core::error::CoreError;
use serde_json::{Map, Value};

use crate::lines::{documents_dump_line, error_line, library_failure};

const DOCS_DIRECTORY: &str = "docs";
const HEX_DIGITS: [char; 16] = [
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'a', 'b', 'c', 'd', 'e', 'f',
];

pub(crate) fn dump_line_for(root: &Path, id: Option<&Value>) -> String {
    match collect_documents(root) {
        Ok(entries) => documents_dump_line(id, &entries),
        Err(error) => error_line(id, &error),
    }
}

pub(crate) fn collect_documents(root: &Path) -> Result<Vec<Value>, CoreError> {
    let mut entries: Vec<(String, Value)> = Vec::new();
    match collect_directory(
        root,
        &root.join(DOCS_DIRECTORY),
        &format!("{DOCS_DIRECTORY}/"),
        &mut entries,
    ) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(library_failure("Error", &error.to_string())),
    }
    entries.sort_by(|left, right| compare_utf16(&left.0, &right.0));
    Ok(entries.into_iter().map(|(_path, entry)| entry).collect())
}

fn collect_directory(
    root: &Path,
    directory: &Path,
    prefix: &str,
    entries: &mut Vec<(String, Value)>,
) -> io::Result<()> {
    for child in fs::read_dir(directory)? {
        let child = child?;
        let absolute = child.path();
        let path = format!("{}{}", prefix, child.file_name().to_string_lossy());
        let file_type = child.file_type()?;
        if file_type.is_symlink() {
            let stored = fs::read_link(&absolute)?.to_string_lossy().into_owned();
            entries.push((path.clone(), symlink_entry(&path, root, &absolute, &stored)));
        } else if file_type.is_dir() {
            entries.push((path.clone(), directory_entry(&path)));
            collect_directory(root, &absolute, &format!("{path}/"), entries)?;
        } else if file_type.is_file() {
            let entry = file_entry(&absolute, &path)?;
            entries.push((path, entry));
        }
    }
    Ok(())
}

fn file_entry(absolute: &Path, path: &str) -> io::Result<Value> {
    let bytes = fs::read(absolute)?;
    let size = u64::try_from(bytes.len()).unwrap_or_default();
    Ok(entry_object(vec![
        ("path", Value::String(path.to_owned())),
        ("kind", Value::String("file".to_owned())),
        ("size", Value::from(size)),
        ("sha256", Value::String(sha256_hex(&bytes))),
    ]))
}

fn symlink_entry(path: &str, root: &Path, absolute: &Path, stored: &str) -> Value {
    entry_object(vec![
        ("path", Value::String(path.to_owned())),
        ("kind", Value::String("symlink".to_owned())),
        (
            "target",
            Value::String(data_relative_target(root, absolute, stored)),
        ),
    ])
}

fn directory_entry(path: &str) -> Value {
    entry_object(vec![
        ("path", Value::String(path.to_owned())),
        ("kind", Value::String("dir".to_owned())),
    ])
}

fn entry_object(fields: Vec<(&str, Value)>) -> Value {
    let mut entry = Map::new();
    for (name, value) in fields {
        entry.insert(name.to_owned(), value);
    }
    Value::Object(entry)
}

fn data_relative_target(root: &Path, link_path: &Path, stored: &str) -> String {
    let parent = link_path.parent().unwrap_or(Path::new("/"));
    let absolute = if stored.starts_with('/') {
        PathBuf::from(stored)
    } else {
        resolve_against(parent, stored)
    };
    relative_path(root, &absolute)
}

fn resolve_against(base: &Path, target: &str) -> PathBuf {
    let base_text = base.to_string_lossy().into_owned();
    let mut segments: Vec<&str> = split_segments(&base_text);
    for segment in target.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            other => segments.push(other),
        }
    }
    PathBuf::from(format!("/{}", segments.join("/")))
}

fn relative_path(base: &Path, target: &Path) -> String {
    let base_text = base.to_string_lossy().into_owned();
    let target_text = target.to_string_lossy().into_owned();
    let base_segments = split_segments(&base_text);
    let target_segments = split_segments(&target_text);
    let shared = base_segments
        .iter()
        .zip(&target_segments)
        .take_while(|(base_segment, target_segment)| base_segment == target_segment)
        .count();
    let mut parts: Vec<&str> = vec![".."; base_segments.len() - shared];
    parts.extend_from_slice(&target_segments[shared..]);
    parts.join("/")
}

fn split_segments(text: &str) -> Vec<&str> {
    text.split('/')
        .filter(|segment| !segment.is_empty())
        .collect()
}

fn compare_utf16(left: &str, right: &str) -> Ordering {
    left.encode_utf16().cmp(right.encode_utf16())
}

fn sha256_hex(bytes: &[u8]) -> String {
    digest::digest(&SHA256, bytes)
        .as_ref()
        .iter()
        .flat_map(|byte| {
            [
                HEX_DIGITS[(byte >> 4) as usize],
                HEX_DIGITS[(byte & 0x0F) as usize],
            ]
        })
        .collect()
}
