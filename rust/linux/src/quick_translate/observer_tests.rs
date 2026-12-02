use x11rb::protocol::xproto::{self, KeyButMask};
use x11rb::x11_utils::Serialize;

use super::super::key_table::{
    ChordKeymap, ChordModifierMasks, KEYSYM_CONTROL_L, KEYSYM_SHIFT_L, MASK_CONTROL, MASK_SHIFT,
};
use super::key_presses;

fn press_event(keycode: u8, state: KeyButMask) -> Vec<u8> {
    let event = xproto::KeyPressEvent {
        response_type: xproto::KEY_PRESS_EVENT,
        detail: keycode,
        sequence: 0,
        time: 0,
        root: 0,
        event: 0,
        child: 0,
        root_x: 0,
        root_y: 0,
        event_x: 0,
        event_y: 0,
        state,
        same_screen: false,
    };
    event.serialize().to_vec()
}

fn other_event(event_type: u8, detail: u8) -> Vec<u8> {
    let event = xproto::KeyReleaseEvent {
        response_type: event_type,
        detail,
        sequence: 0,
        time: 0,
        root: 0,
        event: 0,
        child: 0,
        root_x: 0,
        root_y: 0,
        event_x: 0,
        event_y: 0,
        state: KeyButMask::from(0_u16),
        same_screen: false,
    };
    event.serialize().to_vec()
}

fn framed(event: Vec<u8>) -> Vec<u8> {
    let mut datum = vec![0x0b_u8, 0x37, 0x7b, 0x07];
    datum.extend(event);
    datum
}

#[test]
fn a_key_press_record_decodes_to_keycode_and_modifier_state() {
    let data = framed(press_event(54, KeyButMask::CONTROL));
    assert_eq!(data.len(), 36);
    assert_eq!(
        key_presses(&data),
        vec![(54_u8, u16::from(KeyButMask::CONTROL))]
    );
}

#[test]
fn consecutive_presses_in_one_record_stream_are_all_decoded() {
    let mut data = framed(press_event(37, KeyButMask::from(0_u16)));
    data.extend(framed(press_event(54, KeyButMask::CONTROL)));
    let state_control = u16::from(KeyButMask::CONTROL);
    assert_eq!(
        key_presses(&data),
        vec![(37_u8, 0_u16), (54_u8, state_control)]
    );
}

#[test]
fn releases_and_undecodable_records_are_skipped_without_stalling() {
    let mut data = framed(other_event(xproto::KEY_RELEASE_EVENT, 54));
    data.extend(framed(press_event(54, KeyButMask::CONTROL)));
    let state_control = u16::from(KeyButMask::CONTROL);
    assert_eq!(key_presses(&data), vec![(54_u8, state_control)]);
    let mut junk = vec![0_u8; 72];
    junk.extend(framed(press_event(30, KeyButMask::from(0_u16))));
    assert_eq!(key_presses(&junk), vec![(30_u8, 0_u16)]);
}

fn sample_keymap() -> ChordKeymap {
    ChordKeymap {
        first_keycode: 8,
        keysyms_per_keycode: 2,
        keysyms: vec![
            0,
            0,
            0x63,
            0x43,
            KEYSYM_CONTROL_L,
            KEYSYM_CONTROL_L,
            KEYSYM_SHIFT_L,
            KEYSYM_SHIFT_L,
        ],
        masks: ChordModifierMasks {
            ctrl: MASK_CONTROL,
            shift: MASK_SHIFT,
            alt: 1 << 3,
            meta: 1 << 6,
        },
    }
}

#[test]
fn keycode_plus_state_becomes_the_core_key_event() {
    let keymap = sample_keymap();
    let event = keymap
        .key_event(54, u16::from(KeyButMask::CONTROL))
        .unwrap_or_else(|| panic!("keycode 54 should map"));
    assert_eq!(event.key, "C");
    assert!(event.ctrl);
    assert!(!event.shift);
}

#[test]
fn unmapped_and_modifier_keycodes_produce_no_key_event() {
    let keymap = sample_keymap();
    assert!(
        keymap
            .key_event(37, u16::from(KeyButMask::CONTROL))
            .is_none()
    );
    assert!(keymap.key_event(50, 0).is_none());
    assert!(keymap.key_event(255, 0).is_none());
}

#[test]
fn sample_keymap_rows_decode_through_the_real_parser_shape() {
    let keymap = sample_keymap();
    let data = framed(press_event(54, KeyButMask::SHIFT));
    for (keycode, state) in key_presses(&data) {
        let event = keymap
            .key_event(keycode, state)
            .unwrap_or_else(|| panic!("keycode {keycode} should map"));
        assert_eq!(event.key, "C");
        assert!(event.shift);
    }
}
