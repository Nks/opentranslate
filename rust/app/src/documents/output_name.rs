use super::{node_basename, node_dirname, node_extname};

#[must_use]
pub(crate) fn build_output_filename(file_path: &str, target_language: &str) -> String {
    let directory = node_dirname(file_path);
    let extension = node_extname(file_path);
    let stem = strip_extension(node_basename(file_path), extension);
    let name = format!("{stem}.{target_language}.translated{extension}");
    if directory.ends_with('/') {
        format!("{directory}{name}")
    } else {
        format!("{directory}/{name}")
    }
}

fn strip_extension<'a>(name: &'a str, extension: &str) -> &'a str {
    if extension.is_empty() || name == extension {
        return name;
    }
    name.strip_suffix(extension).unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::build_output_filename;

    #[test]
    fn output_name_mirrors_service_build_output_filename() {
        for (path, target, expected) in [
            ("/docs/report.pdf", "es", "/docs/report.es.translated.pdf"),
            ("/docs/Report.PDF", "ru", "/docs/Report.ru.translated.PDF"),
            ("/docs/noext", "ru", "/docs/noext.ru.translated"),
            ("/docs/a.tar.gz", "de", "/docs/a.tar.de.translated.gz"),
            ("/docs/.txt", "ru", "/docs/.txt.ru.translated"),
            ("/docs/file.", "ru", "/docs/file.ru.translated."),
            ("/x.pdf", "ru", "/x.ru.translated.pdf"),
            ("//a/b.txt", "ru", "//a/b.ru.translated.txt"),
        ] {
            assert_eq!(build_output_filename(path, target), expected, "{path}");
        }
    }

    #[test]
    fn output_name_replaces_nothing_and_checks_nothing() {
        let name = build_output_filename("/docs/.bashrc", "pt");
        assert_eq!(name, "/docs/.bashrc.pt.translated");
    }
}
