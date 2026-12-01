pub const TARGET_HISTORY_MAX: usize = 5;

#[must_use]
pub fn push_target_history(previous: &[String], code: Option<&String>) -> Vec<String> {
    let Some(code) = code else {
        return previous.to_vec();
    };
    if code.is_empty() {
        return previous.to_vec();
    }
    let mut next = vec![code.clone()];
    next.extend(previous.iter().filter(|entry| *entry != code).cloned());
    next.truncate(TARGET_HISTORY_MAX);
    next
}

#[cfg(test)]
mod tests {
    use super::{TARGET_HISTORY_MAX, push_target_history};

    fn codes(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn null_or_empty_target_leaves_history_unchanged_use_language_pair_33_35() {
        let previous = codes(&["fr", "de"]);
        assert_eq!(push_target_history(&previous, None), previous);
        assert_eq!(
            push_target_history(&previous, Some(&String::new())),
            previous
        );
    }

    #[test]
    fn push_moves_code_to_front_and_dedupes_use_language_pair_37_41() {
        let next = push_target_history(&codes(&["de", "fr", "es"]), Some(&"fr".to_owned()));
        assert_eq!(next, codes(&["fr", "de", "es"]));
    }

    #[test]
    fn push_caps_history_at_five_use_language_pair_41_target_history_max_5() {
        let previous = codes(&["a", "b", "c", "d", "e"]);
        let next = push_target_history(&previous, Some(&"new".to_owned()));
        assert_eq!(next.len(), TARGET_HISTORY_MAX);
        assert_eq!(next, codes(&["new", "a", "b", "c", "d"]));
    }
}
