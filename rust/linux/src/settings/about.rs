use super::copy;

#[derive(Clone, Debug, PartialEq)]
pub struct AboutLine {
    pub text: String,
    pub css: &'static str,
}

#[must_use]
pub fn about_lines(version: &str) -> Vec<AboutLine> {
    vec![
        AboutLine {
            text: copy::ABOUT_TITLE.to_owned(),
            css: "heading",
        },
        AboutLine {
            text: copy::ABOUT_TAGLINE.to_owned(),
            css: "",
        },
        AboutLine {
            text: copy::ABOUT_BUILT_WITH.to_owned(),
            css: "",
        },
        AboutLine {
            text: copy::about_version(version),
            css: "dim-label",
        },
        AboutLine {
            text: copy::ABOUT_LICENSE.to_owned(),
            css: "dim-label",
        },
    ]
}

#[cfg(test)]
#[path = "about_tests.rs"]
mod tests;
