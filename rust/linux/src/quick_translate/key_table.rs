use opentranslate_core::KeyEvent;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

const MODIFIER_SLOTS: usize = 8;

#[cfg(test)]
pub const KEYSYM_LOWER_C: u32 = 0x63;
#[cfg(test)]
pub const KEYSYM_LOWER_Q: u32 = 0x71;
#[cfg(test)]
pub const KEYSYM_LOWER_W: u32 = 0x77;
pub const KEYSYM_SHIFT_L: u32 = 0xffe1;
pub const KEYSYM_SHIFT_R: u32 = 0xffe2;
pub const KEYSYM_CONTROL_L: u32 = 0xffe3;
pub const KEYSYM_CONTROL_R: u32 = 0xffe4;
pub const KEYSYM_ALT_L: u32 = 0xffe9;
pub const KEYSYM_ALT_R: u32 = 0xffea;
pub const KEYSYM_SUPER_L: u32 = 0xffeb;
pub const KEYSYM_SUPER_R: u32 = 0xffec;

pub const MASK_SHIFT: u16 = 1 << 0;
pub const MASK_CONTROL: u16 = 1 << 2;
pub const MASK_MOD1: u16 = 1 << 3;
pub const MASK_MOD4: u16 = 1 << 6;

#[must_use]
#[allow(clippy::too_many_lines)]
pub fn key_name_for_keycode(keycode: u8) -> Option<&'static str> {
    match keycode {
        9 => Some("Escape"),
        10 => Some("1"),
        11 => Some("2"),
        12 => Some("3"),
        13 => Some("4"),
        14 => Some("5"),
        15 => Some("6"),
        16 => Some("7"),
        17 => Some("8"),
        18 => Some("9"),
        19 => Some("0"),
        20 => Some("Minus"),
        21 => Some("Equal"),
        22 => Some("Backspace"),
        23 => Some("Tab"),
        24 => Some("Q"),
        25 => Some("W"),
        26 => Some("E"),
        27 => Some("R"),
        28 => Some("T"),
        29 => Some("Y"),
        30 => Some("U"),
        31 => Some("I"),
        32 => Some("O"),
        33 => Some("P"),
        34 => Some("BracketLeft"),
        35 => Some("BracketRight"),
        36 => Some("Enter"),
        38 => Some("A"),
        39 => Some("S"),
        40 => Some("D"),
        41 => Some("F"),
        42 => Some("G"),
        43 => Some("H"),
        44 => Some("J"),
        45 => Some("K"),
        46 => Some("L"),
        47 => Some("Semicolon"),
        48 => Some("Quote"),
        49 => Some("Backquote"),
        51 => Some("Backslash"),
        52 => Some("Z"),
        53 => Some("X"),
        54 => Some("C"),
        55 => Some("V"),
        56 => Some("B"),
        57 => Some("N"),
        58 => Some("M"),
        59 => Some("Comma"),
        60 => Some("Period"),
        61 => Some("Slash"),
        63 => Some("NumpadMultiply"),
        65 => Some("Space"),
        66 => Some("CapsLock"),
        67 => Some("F1"),
        68 => Some("F2"),
        69 => Some("F3"),
        70 => Some("F4"),
        71 => Some("F5"),
        72 => Some("F6"),
        73 => Some("F7"),
        74 => Some("F8"),
        75 => Some("F9"),
        76 => Some("F10"),
        79 => Some("Numpad7"),
        80 => Some("Numpad8"),
        81 => Some("Numpad9"),
        82 => Some("NumpadSubtract"),
        83 => Some("Numpad4"),
        84 => Some("Numpad5"),
        85 => Some("Numpad6"),
        86 => Some("NumpadAdd"),
        87 => Some("Numpad1"),
        88 => Some("Numpad2"),
        89 => Some("Numpad3"),
        90 => Some("Numpad0"),
        91 => Some("NumpadDecimal"),
        95 => Some("F11"),
        96 => Some("F12"),
        104 => Some("NumpadEnter"),
        106 => Some("NumpadDivide"),
        110 => Some("Home"),
        111 => Some("ArrowUp"),
        112 => Some("PageUp"),
        113 => Some("ArrowLeft"),
        114 => Some("ArrowRight"),
        115 => Some("End"),
        116 => Some("ArrowDown"),
        117 => Some("PageDown"),
        118 => Some("Insert"),
        119 => Some("Delete"),
        191 => Some("F13"),
        192 => Some("F14"),
        193 => Some("F15"),
        194 => Some("F16"),
        195 => Some("F17"),
        196 => Some("F18"),
        197 => Some("F19"),
        198 => Some("F20"),
        199 => Some("F21"),
        200 => Some("F22"),
        201 => Some("F23"),
        202 => Some("F24"),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ChordModifierMasks {
    pub ctrl: u16,
    pub meta: u16,
    pub alt: u16,
    pub shift: u16,
}

#[must_use]
pub fn modifier_masks(
    modifier_keycodes: &[Vec<u8>],
    keysym_of: impl Fn(u8) -> Vec<u32>,
) -> ChordModifierMasks {
    let mut masks = ChordModifierMasks::default();
    for (slot_index, keycodes) in modifier_keycodes.iter().take(8).enumerate() {
        let mask_bit = 1u16 << slot_index;
        let keysyms: Vec<u32> = keycodes
            .iter()
            .flat_map(|keycode| keysym_of(*keycode))
            .collect();
        if keysyms.contains(&KEYSYM_CONTROL_L) || keysyms.contains(&KEYSYM_CONTROL_R) {
            masks.ctrl |= mask_bit;
        }
        if keysyms.contains(&KEYSYM_SHIFT_L) || keysyms.contains(&KEYSYM_SHIFT_R) {
            masks.shift |= mask_bit;
        }
        if keysyms.contains(&KEYSYM_ALT_L) || keysyms.contains(&KEYSYM_ALT_R) {
            masks.alt |= mask_bit;
        }
        if keysyms.contains(&KEYSYM_SUPER_L) || keysyms.contains(&KEYSYM_SUPER_R) {
            masks.meta |= mask_bit;
        }
    }
    if masks.shift == 0 {
        masks.shift = MASK_SHIFT;
    }
    if masks.ctrl == 0 {
        masks.ctrl = MASK_CONTROL;
    }
    if masks.alt == 0 {
        masks.alt = MASK_MOD1;
    }
    if masks.meta == 0 {
        masks.meta = MASK_MOD4;
    }
    masks
}

impl ChordModifierMasks {
    #[must_use]
    pub fn key_event(self, key: &str, state_mask: u16) -> KeyEvent {
        KeyEvent {
            key: key.to_owned(),
            meta: state_mask & self.meta != 0,
            ctrl: state_mask & self.ctrl != 0,
            alt: state_mask & self.alt != 0,
            shift: state_mask & self.shift != 0,
        }
    }
}

pub struct ChordKeymap {
    pub(crate) first_keycode: u8,
    pub(crate) keysyms_per_keycode: usize,
    pub(crate) keysyms: Vec<u32>,
    pub(crate) masks: ChordModifierMasks,
}

impl ChordKeymap {
    pub(crate) fn from_server(conn: &RustConnection) -> Result<Self, String> {
        let min = conn.setup().min_keycode;
        let max = conn.setup().max_keycode;
        let count = max.saturating_sub(min).saturating_add(1);
        let mapping = conn
            .get_keyboard_mapping(min, count)
            .map_err(|error| error.to_string())?
            .reply()
            .map_err(|error| error.to_string())?;
        let modifier_mapping = conn
            .get_modifier_mapping()
            .map_err(|error| error.to_string())?
            .reply()
            .map_err(|error| error.to_string())?;
        let keysyms_per_keycode = usize::from(mapping.keysyms_per_keycode.max(1));
        let keycodes_per_modifier = modifier_mapping.keycodes.len() / MODIFIER_SLOTS;
        let slots: Vec<Vec<u8>> = (0..MODIFIER_SLOTS)
            .map(|slot| {
                let start = slot * keycodes_per_modifier;
                let end = start + keycodes_per_modifier;
                modifier_mapping.keycodes[start..end]
                    .iter()
                    .copied()
                    .filter(|keycode| *keycode != 0)
                    .collect()
            })
            .collect();
        let this = Self {
            first_keycode: min,
            keysyms_per_keycode,
            keysyms: mapping.keysyms,
            masks: ChordModifierMasks::default(),
        };
        let masks = modifier_masks(&slots, |keycode| this.keysyms_for(keycode));
        Ok(Self { masks, ..this })
    }

    fn keysyms_for(&self, keycode: u8) -> Vec<u32> {
        if keycode < self.first_keycode {
            return Vec::new();
        }
        let index = usize::from(keycode - self.first_keycode) * self.keysyms_per_keycode;
        self.keysyms
            .get(index..index + self.keysyms_per_keycode)
            .map_or_default(<[u32]>::to_vec)
    }

    #[must_use]
    pub fn key_event(&self, keycode: u8, state_mask: u16) -> Option<KeyEvent> {
        let name = key_name_for_keycode(keycode)?;
        Some(self.masks.key_event(name, state_mask))
    }
}

#[cfg(test)]
#[must_use]
pub fn keycode_for_keysym(conn: &RustConnection, keysym: u32) -> Option<u8> {
    let min = conn.setup().min_keycode;
    let max = conn.setup().max_keycode;
    let count = max.saturating_sub(min).saturating_add(1);
    let mapping = conn.get_keyboard_mapping(min, count).ok()?.reply().ok()?;
    let stride = usize::from(mapping.keysyms_per_keycode.max(1));
    mapping
        .keysyms
        .chunks(stride)
        .enumerate()
        .find(|(_offset, columns)| columns.contains(&keysym))
        .and_then(|(offset, _columns)| {
            let offset = u8::try_from(offset).ok()?;
            min.checked_add(offset)
        })
}

#[cfg(test)]
#[path = "key_table_tests.rs"]
mod tests;
