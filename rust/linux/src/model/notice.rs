use crate::copy;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub title: &'static str,
    pub description: String,
}

#[must_use]
pub fn failure_notice(description: String) -> Notice {
    Notice {
        title: copy::TOAST_TITLE,
        description,
    }
}

#[cfg(test)]
mod tests {
    use super::failure_notice;

    #[test]
    fn failure_notice_carries_the_error_title_and_raw_message_use_handle_error_13_19() {
        let notice = failure_notice("settings file locked".to_owned());
        assert_eq!(notice.title, "Error");
        assert_eq!(notice.description, "settings file locked");
    }
}
