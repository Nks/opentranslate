use super::about_lines;

#[test]
fn about_keeps_todays_text_and_adds_the_app_version() {
    let lines = about_lines("9.9.9");
    let texts: Vec<&str> = lines.iter().map(|line| line.text.as_str()).collect();
    assert_eq!(texts[0], "OpenTranslate Desktop");
    assert_eq!(
        texts[1],
        "MIT-licensed desktop translator with a two-pane workflow."
    );
    assert!(texts.contains(&"License: MIT"));
    assert!(texts.contains(&"Version 9.9.9"));
}

#[test]
fn built_with_line_drops_the_electron_stack() {
    let texts: Vec<String> = about_lines("0").into_iter().map(|line| line.text).collect();
    let joined = texts.join("\n");
    assert!(!joined.contains("Electron"));
    assert!(!joined.contains("Nuxt"));
    assert!(joined.contains("Built with Rust, GTK 4, and libadwaita."));
}

#[test]
fn core_version_line_is_shipped() {
    let version = opentranslate_core::version();
    let texts: Vec<String> = about_lines(version)
        .into_iter()
        .map(|line| line.text)
        .collect();
    assert!(texts.iter().any(|text| text.starts_with("Version ")));
}
