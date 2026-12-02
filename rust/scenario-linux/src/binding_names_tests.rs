use super::Binding;
use crate::difference::DifferenceCheck;
use crate::scenario::StepTarget;

fn linux_binding() -> Binding {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/parity/scenario-runner/bindings/linux.json"
    );
    let text = std::fs::read_to_string(path).expect("linux.json readable");
    Binding::parse(&text).expect("binding valid")
}

#[test]
fn error_flow_buttons_resolve_to_the_accessible_names_the_app_sets() {
    let binding = linux_binding();
    let accessible_names: [&str; 6] = [
        "Open provider settings",
        "Dismiss error",
        "Retry translation",
        "Show error details",
        "Hide error details",
        "Copy error detail",
    ];
    for name in accessible_names {
        let resolved = binding.resolve_target(&StepTarget {
            role: "button".to_owned(),
            name: name.to_owned(),
        });
        assert_eq!(resolved.role, "button", "role for {name}");
        assert_eq!(resolved.name, name, "binding for {name}");
    }
}

#[test]
fn history_and_settings_row_targets_resolve_to_the_accessible_names_the_app_sets() {
    let binding = linux_binding();
    let resolved_open = binding.resolve_target(&StepTarget {
        role: "button".to_owned(),
        name: "Reopen in editor".to_owned(),
    });
    assert_eq!(resolved_open.name, "Reopen in editor");
    let resolved_delete = binding.resolve_target(&StepTarget {
        role: "button".to_owned(),
        name: "Delete entry".to_owned(),
    });
    assert_eq!(resolved_delete.name, "Delete entry");
    let resolved_recorder = binding.resolve_target(&StepTarget {
        role: "button".to_owned(),
        name: "Quick translate shortcut".to_owned(),
    });
    assert_eq!(resolved_recorder.name, "Quick translate shortcut");
    let resolved_retention = binding.resolve_target(&StepTarget {
        role: "combobox".to_owned(),
        name: "History retention mode".to_owned(),
    });
    assert_eq!(resolved_retention.role, "combo box");
    assert_eq!(resolved_retention.name, "History retention mode");
}

#[test]
fn settings_26_endpoint_steps_record_the_saved_setting_difference() {
    let binding = linux_binding();
    for step in [6_u64, 13_u64] {
        let difference = binding
            .difference_for("settings-26", step)
            .unwrap_or_else(|| panic!("settings-26 step {step} needs a recorded difference"));
        assert!(
            difference
                .map
                .contains("Settings > Providers endpoint entry"),
            "{}",
            difference.map
        );
        assert_eq!(
            difference.check,
            DifferenceCheck::SavedSetting {
                key: "providers.libretranslate.endpoint".to_owned(),
                value: "<fake>".to_owned(),
            }
        );
    }
    let group_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/parity/scenarios/settings.json"
    );
    let raw = std::fs::read_to_string(group_path).expect("settings.json readable");
    let scenarios =
        crate::scenario::parse_scenarios(&raw, "settings.json").expect("settings group valid");
    binding
        .validate_against(&scenarios)
        .expect("recorded differences point at real steps");
}
