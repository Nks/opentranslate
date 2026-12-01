use opentranslate_core::{format_shortcut_for_display, validate_quick_translate_shortcut};

use super::copy;

#[allow(clippy::struct_excessive_bools)]
pub struct RecorderKeyInput {
    pub name: String,
    pub unicode: Option<char>,
    pub meta: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

#[derive(Debug, PartialEq)]
pub enum RecorderOutcome {
    Ignored,
    Cancelled,
    Error(String),
    Committed(String),
}

pub struct RecorderModel {
    platform: String,
    accelerator: String,
    recording: bool,
}

impl RecorderModel {
    #[must_use]
    pub fn new(platform: &str, accelerator: &str) -> Self {
        Self {
            platform: platform.to_owned(),
            accelerator: accelerator.to_owned(),
            recording: false,
        }
    }

    #[must_use]
    pub fn is_recording(&self) -> bool {
        self.recording
    }

    pub fn set_accelerator(&mut self, accelerator: &str) {
        if self.accelerator != accelerator {
            accelerator.clone_into(&mut self.accelerator);
            self.recording = false;
        }
    }

    pub fn toggle(&mut self) {
        self.recording = !self.recording;
    }

    pub fn cancel(&mut self) {
        self.recording = false;
    }

    #[must_use]
    pub fn display_value(&self) -> String {
        format_shortcut_for_display(&self.accelerator, &self.platform)
    }

    #[must_use]
    pub fn has_value(&self) -> bool {
        !self.accelerator.is_empty()
    }

    #[must_use]
    pub fn button_text(&self) -> String {
        if self.recording {
            return copy::RECORDER_RECORDING.to_owned();
        }
        if self.has_value() {
            return self.display_value();
        }
        copy::RECORDER_UNSET.to_owned()
    }

    #[must_use]
    pub fn shows_clear(&self) -> bool {
        !self.recording && self.has_value()
    }

    #[must_use]
    pub fn shows_cancel(&self) -> bool {
        self.recording
    }

    pub fn handle_key(&mut self, input: &RecorderKeyInput) -> RecorderOutcome {
        if !self.recording {
            return RecorderOutcome::Ignored;
        }
        if input.name == "Escape" {
            self.recording = false;
            return RecorderOutcome::Cancelled;
        }
        let Some(key) = trigger_key(input) else {
            return RecorderOutcome::Ignored;
        };
        let modifiers = modifier_tokens(input);
        if modifiers.is_empty() {
            return RecorderOutcome::Error(copy::RECORDER_MISSING_MODIFIER.to_owned());
        }
        let accelerator = format!("{}+{key}+{key}", modifiers.join("+"));
        if let Some(rejection) = validate_quick_translate_shortcut(&accelerator, &self.platform)
            .into_iter()
            .next()
        {
            return RecorderOutcome::Error(rejection);
        }
        self.recording = false;
        RecorderOutcome::Committed(accelerator)
    }
}

fn trigger_key(input: &RecorderKeyInput) -> Option<String> {
    if let Some(character) = input.unicode {
        if character.is_ascii_alphanumeric() {
            return Some(character.to_ascii_uppercase().to_string());
        }
        return None;
    }
    function_key_name(&input.name)
}

fn function_key_name(name: &str) -> Option<String> {
    let digits = name.strip_prefix(['F', 'f'])?;
    let bytes = digits.as_bytes();
    if bytes.is_empty() || bytes.len() > 2 || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    if digits.starts_with('0') {
        return None;
    }
    let number = digits.parse::<u32>().ok()?;
    if !(1..=24).contains(&number) {
        return None;
    }
    Some(format!("F{number}"))
}

fn modifier_tokens(input: &RecorderKeyInput) -> Vec<&'static str> {
    let mut tokens = Vec::new();
    if input.meta {
        tokens.push("Meta");
    }
    if input.ctrl {
        tokens.push("Ctrl");
    }
    if input.alt {
        tokens.push("Alt");
    }
    if input.shift {
        tokens.push("Shift");
    }
    tokens
}

#[cfg(test)]
#[path = "recorder_tests.rs"]
mod tests;
