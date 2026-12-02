use super::{
    ChordModifierMasks, KEYSYM_ALT_L, KEYSYM_CONTROL_L, KEYSYM_SHIFT_L, KEYSYM_SUPER_L,
    MASK_CONTROL, MASK_MOD4, MASK_SHIFT, key_name_for_keycode, modifier_masks,
};

#[test]
fn default_chord_key_maps_from_its_physical_keycode() {
    assert_eq!(key_name_for_keycode(54), Some("C"));
    assert_eq!(key_name_for_keycode(38), Some("A"));
    assert_eq!(key_name_for_keycode(44), Some("J"));
    assert_eq!(key_name_for_keycode(46), Some("L"));
}

#[test]
fn letters_and_digits_cover_the_full_default_and_allowed_range() {
    for keycode in [24, 25, 26, 27, 28, 29, 30, 31, 32, 33] {
        assert!(
            key_name_for_keycode(keycode).is_some(),
            "row 1 keycode {keycode}"
        );
    }
    for keycode in [38, 39, 40, 41, 42, 43, 44, 45, 46] {
        assert!(
            key_name_for_keycode(keycode).is_some(),
            "row 2 keycode {keycode}"
        );
    }
    for keycode in [52, 53, 54, 55, 56, 57, 58] {
        assert!(
            key_name_for_keycode(keycode).is_some(),
            "row 3 keycode {keycode}"
        );
    }
    for keycode in 10..=19_u8 {
        assert!(
            key_name_for_keycode(keycode).is_some(),
            "digit keycode {keycode}"
        );
    }
}

#[test]
fn punctuation_and_named_keys_match_the_uiohook_names() {
    assert_eq!(key_name_for_keycode(65), Some("Space"));
    assert_eq!(key_name_for_keycode(20), Some("Minus"));
    assert_eq!(key_name_for_keycode(21), Some("Equal"));
    assert_eq!(key_name_for_keycode(34), Some("BracketLeft"));
    assert_eq!(key_name_for_keycode(35), Some("BracketRight"));
    assert_eq!(key_name_for_keycode(48), Some("Quote"));
    assert_eq!(key_name_for_keycode(47), Some("Semicolon"));
    assert_eq!(key_name_for_keycode(51), Some("Backslash"));
    assert_eq!(key_name_for_keycode(59), Some("Comma"));
    assert_eq!(key_name_for_keycode(60), Some("Period"));
    assert_eq!(key_name_for_keycode(61), Some("Slash"));
    assert_eq!(key_name_for_keycode(49), Some("Backquote"));
    assert_eq!(key_name_for_keycode(36), Some("Enter"));
    assert_eq!(key_name_for_keycode(9), Some("Escape"));
    assert_eq!(key_name_for_keycode(22), Some("Backspace"));
    assert_eq!(key_name_for_keycode(23), Some("Tab"));
    assert_eq!(key_name_for_keycode(66), Some("CapsLock"));
    assert_eq!(key_name_for_keycode(119), Some("Delete"));
    assert_eq!(key_name_for_keycode(110), Some("Home"));
    assert_eq!(key_name_for_keycode(112), Some("PageUp"));
    assert_eq!(key_name_for_keycode(117), Some("PageDown"));
    assert_eq!(key_name_for_keycode(115), Some("End"));
}

#[test]
fn arrow_keys_keep_their_physical_positions() {
    assert_eq!(key_name_for_keycode(111), Some("ArrowUp"));
    assert_eq!(key_name_for_keycode(114), Some("ArrowRight"));
    assert_eq!(key_name_for_keycode(113), Some("ArrowLeft"));
    assert_eq!(key_name_for_keycode(116), Some("ArrowDown"));
}

#[test]
fn insert_and_the_extended_function_keys_are_named() {
    assert_eq!(key_name_for_keycode(118), Some("Insert"));
    assert_eq!(key_name_for_keycode(67), Some("F1"));
    assert_eq!(key_name_for_keycode(76), Some("F10"));
    assert_eq!(key_name_for_keycode(95), Some("F11"));
    assert_eq!(key_name_for_keycode(96), Some("F12"));
    assert_eq!(key_name_for_keycode(191), Some("F13"));
    assert_eq!(key_name_for_keycode(199), Some("F21"));
    assert_eq!(key_name_for_keycode(202), Some("F24"));
}

#[test]
fn numpad_keys_are_named() {
    assert_eq!(key_name_for_keycode(90), Some("Numpad0"));
    assert_eq!(key_name_for_keycode(87), Some("Numpad1"));
    assert_eq!(key_name_for_keycode(79), Some("Numpad7"));
    assert_eq!(key_name_for_keycode(91), Some("NumpadDecimal"));
    assert_eq!(key_name_for_keycode(63), Some("NumpadMultiply"));
    assert_eq!(key_name_for_keycode(86), Some("NumpadAdd"));
    assert_eq!(key_name_for_keycode(82), Some("NumpadSubtract"));
    assert_eq!(key_name_for_keycode(106), Some("NumpadDivide"));
    assert_eq!(key_name_for_keycode(104), Some("NumpadEnter"));
}

#[test]
fn modifier_keycodes_have_no_chord_name() {
    for keycode in [37_u8, 50, 62, 64, 105, 108, 133, 134] {
        assert_eq!(key_name_for_keycode(keycode), None, "modifier {keycode}");
    }
}

#[test]
fn masks_classify_by_the_keysyms_in_each_modifier_slot() {
    let slots: Vec<Vec<u8>> = vec![
        vec![1_u8],
        vec![2_u8],
        vec![3_u8],
        vec![4_u8],
        vec![],
        vec![],
        vec![5_u8],
        vec![],
    ];
    let keysyms_of = |keycode: u8| match keycode {
        1 => vec![KEYSYM_SHIFT_L],
        3 => vec![KEYSYM_CONTROL_L],
        4 => vec![0x00, KEYSYM_ALT_L],
        5 => vec![KEYSYM_SUPER_L],
        _ => vec![0],
    };
    let masks = modifier_masks(&slots, keysyms_of);
    assert_eq!(masks.shift, MASK_SHIFT);
    assert_eq!(masks.ctrl, MASK_CONTROL);
    assert_eq!(masks.alt, 1 << 3);
    assert_eq!(masks.meta, MASK_MOD4);
}

#[test]
fn empty_modifier_mapping_falls_back_to_the_core_protocol_masks() {
    let masks = modifier_masks(&[], |_| vec![0]);
    assert_eq!(masks.shift, MASK_SHIFT);
    assert_eq!(masks.ctrl, MASK_CONTROL);
}

#[test]
fn ctrl_c_press_decodes_to_the_chord_detector_shape() {
    let masks = ChordModifierMasks {
        ctrl: MASK_CONTROL,
        meta: MASK_MOD4,
        alt: 1 << 3,
        shift: MASK_SHIFT,
    };
    let pressed = masks.key_event("C", MASK_CONTROL);
    assert_eq!(pressed.key, "C");
    assert!(pressed.ctrl);
    assert!(!pressed.meta);
    assert!(!pressed.alt);
    assert!(!pressed.shift);
    let super_pressed = masks.key_event("C", MASK_MOD4 | MASK_SHIFT);
    assert!(super_pressed.meta);
    assert!(super_pressed.shift);
    assert!(!super_pressed.ctrl);
}
