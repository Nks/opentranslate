use crate::types::quick_translate::ParsedShortcut;

const DISPLAY_LABELS: [(&str, &str, &str); 4] = [
    ("meta", "⌘", "Win"),
    ("ctrl", "⌃", "Ctrl"),
    ("alt", "⌥", "Alt"),
    ("shift", "⇧", "Shift"),
];

/// Port of `formatShortcutForDisplay` (`shared/shortcuts/quick-translate.ts:208`)
/// taking an accelerator string, the `rust/CONTRACT.md` section 7 signature:
/// an accelerator that fails to parse renders raw, the fallback
/// `quick-translate-controller.ts` `formatPrevious` uses for stored values.
#[must_use]
pub fn format_shortcut_for_display(accelerator: &str, platform: &str) -> String {
    match super::accelerator::parse_quick_translate_shortcut(accelerator, platform) {
        Ok(shortcut) => display_shortcut(&shortcut, platform),
        Err(_) => accelerator.to_owned(),
    }
}

#[must_use]
pub(crate) fn display_shortcut(shortcut: &ParsedShortcut, platform: &str) -> String {
    let mut parts: Vec<&str> = shortcut
        .modifiers
        .iter()
        .map(|modifier| display_label(modifier, platform))
        .collect();
    parts.push(shortcut.key.as_str());
    if shortcut.chord == "double" {
        parts.push(shortcut.key.as_str());
    }
    parts.join("+")
}

fn display_label(modifier: &str, platform: &str) -> &'static str {
    DISPLAY_LABELS
        .iter()
        .find(|(name, _, _)| *name == modifier)
        .map_or(
            "",
            |(_, darwin, other)| {
                if platform == "darwin" { darwin } else { other }
            },
        )
}
