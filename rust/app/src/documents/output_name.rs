use std::ffi::OsStr;
use std::path::Path;

#[must_use]
pub(crate) fn build_output_filename(file_path: &str, target_language: &str) -> String {
    let path = Path::new(file_path);
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let translated = match path.extension().map(OsStr::to_string_lossy) {
        Some(extension) => format!("{stem}.{target_language}.translated.{extension}"),
        None => format!("{stem}.{target_language}.translated"),
    };
    path.with_file_name(translated).display().to_string()
}

#[cfg(test)]
mod tests {
    use super::build_output_filename;

    #[test]
    fn output_name_places_the_language_and_translated_markers() {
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
