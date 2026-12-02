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
fn documents_targets_resolve_to_the_accessible_names_the_app_sets() {
    let binding = linux_binding();
    for name in [
        "Choose file",
        "Translate document",
        "Show in folder",
        "Copy output path",
        "Copy error details",
    ] {
        let resolved = binding.resolve_target(&StepTarget {
            role: "button".to_owned(),
            name: name.to_owned(),
        });
        assert_eq!(resolved.role, "button", "role for {name}");
        assert_eq!(resolved.name, name, "binding for {name}");
    }
    let resolved_nav = binding.resolve_target(&StepTarget {
        role: "link".to_owned(),
        name: "Documents".to_owned(),
    });
    assert_eq!(resolved_nav.role, "button");
    assert_eq!(resolved_nav.name, "Documents");
    let resolved_row = binding.resolve_target(&StepTarget {
        role: "text".to_owned(),
        name: "Selected document".to_owned(),
    });
    assert_eq!(resolved_row.role, "list item");
    assert_eq!(resolved_row.name, "Selected document");
}

#[test]
fn documents_capability_targets_bind_to_the_accessible_names_the_app_sets() {
    let binding = linux_binding();
    let capability = binding.resolve_target(&StepTarget {
        role: "status".to_owned(),
        name: "Document capability".to_owned(),
    });
    assert_eq!(capability.role, "panel");
    assert_eq!(capability.name, "Document capability");
    let formats = binding.resolve_target(&StepTarget {
        role: "list".to_owned(),
        name: "Supported formats".to_owned(),
    });
    assert_eq!(formats.role, "panel");
    assert_eq!(formats.name, "Supported formats");
}

#[test]
fn documents_group_records_no_differences_so_findings_fail() {
    let binding = linux_binding();
    let group_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/parity/scenarios/documents.json"
    );
    let raw = std::fs::read_to_string(group_path).expect("documents.json readable");
    let scenarios =
        crate::scenario::parse_scenarios(&raw, "documents.json").expect("documents group valid");
    binding
        .validate_against(&scenarios)
        .expect("documents binding points at real steps");
    for scenario in &scenarios {
        for step in 0..scenario.steps.len() {
            let index = u64::try_from(step).unwrap_or(u64::MAX);
            assert!(
                binding.difference_for(&scenario.id, index).is_none(),
                "{} step {index}: the missing capability status and the always-shown selected document rows must fail as app findings",
                scenario.id
            );
        }
    }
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
