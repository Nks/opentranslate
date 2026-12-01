//! Document file layer, ported from `electron/services/documents/`
//! (`source-file.ts`, `output-file.ts`, `service.ts:69-78`) per
//! `rust/research/ipc-documents.md` sections 7.1 to 7.7 and `rust/CONTRACT.md`
//! 6.4 Group D. Consumed by the `Core` document channels
//! (`rust/app/src/core/documents.rs`), which add the provider capability
//! checks and the selection state on top of it.

pub(crate) mod output_name;
pub(crate) mod output_write;
pub(crate) mod screening;

#[must_use]
pub(crate) fn node_basename(path: &str) -> &str {
    last_segment(trim_trailing_slashes(path))
}

#[must_use]
pub(crate) fn node_extname(path: &str) -> &str {
    let name = node_basename(path);
    if name == ".." {
        return "";
    }
    match name.rfind('.') {
        Some(index) if index > 0 => &name[index..],
        _ => "",
    }
}

#[must_use]
pub(crate) fn node_dirname(path: &str) -> &str {
    let trimmed = trim_trailing_slashes_keep_root(path);
    match trimmed.rfind('/') {
        None => ".",
        Some(0) => "/",
        Some(index) if trimmed.starts_with("//") && index == 1 => "//",
        Some(index) => &trimmed[..index],
    }
}

fn trim_trailing_slashes(path: &str) -> &str {
    trim_slashes(path, 0)
}

fn trim_trailing_slashes_keep_root(path: &str) -> &str {
    trim_slashes(path, 1)
}

fn trim_slashes(path: &str, floor: usize) -> &str {
    let bytes = path.as_bytes();
    let mut end = bytes.len();
    while end > floor && bytes[end - 1] == b'/' {
        end -= 1;
    }
    &path[..end]
}

fn last_segment(trimmed: &str) -> &str {
    match trimmed.rfind('/') {
        Some(index) => &trimmed[index + 1..],
        None => trimmed,
    }
}

#[cfg(test)]
mod tests {
    use super::{node_basename, node_dirname, node_extname};

    #[test]
    fn extname_follows_node_posix_on_the_pinned_forms() {
        for (path, expected) in [
            (".bashrc", ""),
            ("file.", "."),
            ("a.tar.gz", ".gz"),
            ("noext", ""),
            ("Report.PDF", ".PDF"),
            ("/docs/report.pdf", ".pdf"),
            ("/docs/.bashrc", ""),
            ("", ""),
            (".", ""),
            ("..", ""),
            ("...", "."),
            ("/", ""),
            ("/docs/file.", "."),
            ("/docs/..", ""),
            ("/a.b/c.txt", ".txt"),
            ("..7", ".7"),
        ] {
            assert_eq!(node_extname(path), expected, "extname({path:?})");
        }
    }

    #[test]
    fn basename_follows_node_posix() {
        for (path, expected) in [
            ("", ""),
            ("/", ""),
            ("/a", "a"),
            ("/a/", "a"),
            ("/a/b", "b"),
            ("/a/b/", "b"),
            ("/.hidden", ".hidden"),
            ("a.tar.gz", "a.tar.gz"),
            ("/docs/Report.PDF", "Report.PDF"),
        ] {
            assert_eq!(node_basename(path), expected, "basename({path:?})");
        }
    }

    #[test]
    fn dirname_follows_node_posix() {
        for (path, expected) in [
            ("", "."),
            (".", "."),
            ("a", "."),
            ("a/b", "a"),
            ("a/b/", "a"),
            ("/", "/"),
            ("/a", "/"),
            ("/a/b", "/a"),
            ("/a/b/", "/a"),
            ("//a", "//"),
            ("//a/b", "//a"),
            ("/.hidden", "/"),
        ] {
            assert_eq!(node_dirname(path), expected, "dirname({path:?})");
        }
    }
}
