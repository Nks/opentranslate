/// Platform whose modifier rules the accelerator parser resolves against,
/// named by the `linux` and `darwin` strings it maps to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsPlatform {
    Linux,
    Darwin,
}

impl SettingsPlatform {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Linux => "linux",
            Self::Darwin => "darwin",
        }
    }
}

pub(crate) fn validate_quick_translate_shortcut(
    accelerator: &str,
    platform: SettingsPlatform,
) -> Vec<String> {
    crate::quick_translate::validate_quick_translate_shortcut(accelerator, platform.as_str())
}

#[cfg(test)]
mod tests {
    use super::{SettingsPlatform, validate_quick_translate_shortcut};

    const PLATFORMS: [SettingsPlatform; 2] = [SettingsPlatform::Linux, SettingsPlatform::Darwin];

    #[test]
    fn platform_values_are_the_ported_shortcut_strings() {
        assert_eq!(SettingsPlatform::Linux.as_str(), "linux");
        assert_eq!(SettingsPlatform::Darwin.as_str(), "darwin");
    }

    #[test]
    fn valid_accelerators_have_no_issues() {
        for platform in PLATFORMS {
            for accelerator in [
                "CommandOrControl+C+C",
                "Ctrl+Shift+X",
                "CmdOrCtrl+F12+F12",
                "ctrl+c+ c",
                "CommandOrControl+Shift+T",
            ] {
                assert!(
                    validate_quick_translate_shortcut(accelerator, platform).is_empty(),
                    "expected valid on {}: {accelerator}",
                    platform.as_str()
                );
            }
        }
    }

    #[test]
    fn invalid_accelerators_report_verbatim_messages() {
        let cases = [
            ("", "Shortcut accelerator must be a non-empty string"),
            ("  ", "Shortcut accelerator must be a non-empty string"),
            ("C+C", "Shortcut must include at least one modifier"),
            (
                "Ctrl",
                "Shortcut must include at least one modifier and one key",
            ),
            (
                "Ctrl+C+X",
                "Chord shortcut must repeat the same key twice (e.g. C+C)",
            ),
            (
                "Shift",
                "Shortcut must include at least one modifier and one key",
            ),
            (
                "Ctrl+C+C+C",
                "Shortcut supports at most two trailing key presses",
            ),
        ];
        for platform in PLATFORMS {
            for (accelerator, expected) in cases {
                let issues = validate_quick_translate_shortcut(accelerator, platform);
                assert_eq!(issues, vec![expected.to_owned()], "case: {accelerator}");
            }
        }
    }

    #[test]
    fn modifier_only_is_not_a_key() {
        for platform in PLATFORMS {
            assert_eq!(
                validate_quick_translate_shortcut("Ctrl+Shift", platform),
                vec!["Shortcut must include a non-modifier key".to_owned()]
            );
        }
    }

    #[test]
    fn key_names_are_normalized_before_the_repeat_check() {
        for platform in PLATFORMS {
            assert_eq!(
                validate_quick_translate_shortcut("Ctrl+c+C", platform),
                Vec::<String>::new()
            );
            assert_eq!(
                validate_quick_translate_shortcut("Ctrl+f12+F12", platform),
                Vec::<String>::new()
            );
            assert_ne!(
                validate_quick_translate_shortcut("Ctrl+f1+F2", platform),
                Vec::<String>::new()
            );
        }
    }
}
