use atspi::proxy::accessible::AccessibleProxy;

use crate::combo;
use crate::exec::Session;
use crate::scenario::StepTarget;
use crate::timeouts;
use crate::tree;

const LABEL_VALUE_ROLES: [&str; 3] = ["toggle button", "combo box", "list item"];

#[derive(Default)]
struct ValueReads {
    numeric: Option<String>,
    own_text: Option<String>,
    description: Option<String>,
    channel_texts: Vec<String>,
    displayed: String,
}

#[must_use]
fn value_shows(role: &str, reads: &ValueReads, expected: &str) -> bool {
    if reads.numeric.is_some() && expected.parse::<f64>().is_ok() {
        return reads.numeric.as_deref() == Some(expected);
    }
    if let Some(contents) = &reads.own_text {
        if contents == expected {
            return true;
        }
        if !LABEL_VALUE_ROLES.contains(&role) {
            return false;
        }
    }
    if !expected.is_empty()
        && reads
            .description
            .as_deref()
            .is_some_and(|description| tree::exact_text_matches(description, expected))
    {
        return true;
    }
    if !LABEL_VALUE_ROLES.contains(&role) {
        return false;
    }
    if combo::exact_any(&reads.channel_texts, expected) {
        return true;
    }
    tree::exact_text_matches(&reads.displayed, expected)
}

impl Session {
    pub async fn expect_value(&self, target: &StepTarget, value: &str) -> Result<(), String> {
        let expected = self.resolved(value);
        let outcome = self
            .retry(timeouts::STEP_TIMEOUT, || async {
                let Some(node) = self.locate_target_visible(target).await else {
                    return Ok(None);
                };
                Ok(self.node_shows_value(&node, &expected).await?.then_some(()))
            })
            .await;
        match outcome {
            Ok(()) => Ok(()),
            Err(reason) => Err(format!(
                "{reason}{}",
                self.value_evidence_note(target, &expected).await
            )),
        }
    }

    async fn node_shows_value(
        &self,
        node: &AccessibleProxy<'static>,
        expected: &str,
    ) -> Result<bool, String> {
        let inspected = tree::inspect(node).await?;
        let mut reads = ValueReads::default();
        if inspected.interfaces.iter().any(|iface| iface == "Value")
            && expected.parse::<f64>().is_ok()
        {
            reads.numeric = Some(tree::numeric_value(node).await?.to_string());
        }
        if inspected.interfaces.iter().any(|iface| iface == "Text") {
            reads.own_text = Some(tree::text_content(node).await?);
        }
        if !expected.is_empty() {
            reads.description = Some(
                node.description()
                    .await
                    .map_err(|error| format!("description read failed: {error}"))?,
            );
        }
        if LABEL_VALUE_ROLES.contains(&inspected.role.as_str()) {
            reads.channel_texts = self.tree.candidate_values(node).await;
            reads
                .channel_texts
                .extend(self.tree.own_label_texts(node).await);
            reads.displayed = self.tree.displayed_text(node).await;
        }
        Ok(value_shows(&inspected.role, &reads, expected))
    }

    async fn value_evidence_note(&self, target: &StepTarget, expected: &str) -> String {
        let name = self.target_name(target);
        let Some(node) = self.locate_target_visible(target).await else {
            return format!("; evidence: no visible node for {name:?}");
        };
        let Ok(inspected) = tree::inspect(&node).await else {
            return "; evidence: the visible node is unreadable".to_owned();
        };
        let mut reads = Vec::new();
        if inspected.interfaces.iter().any(|iface| iface == "Text") {
            match tree::text_content(&node).await {
                Ok(contents) => reads.push(format!(
                    "text-length={} text-equals-expected={}",
                    contents.chars().count(),
                    contents == expected
                )),
                Err(error) => reads.push(format!("text-read-failed={error}")),
            }
        }
        if inspected.interfaces.iter().any(|iface| iface == "Value") {
            match tree::numeric_value(&node).await {
                Ok(value) => reads.push(format!(
                    "value-equals-expected={}",
                    value.to_string() == expected
                )),
                Err(error) => reads.push(format!("value-read-failed={error}")),
            }
        }
        reads.push(format!(
            "editable={}",
            inspected
                .interfaces
                .iter()
                .any(|iface| iface == "EditableText")
        ));
        let description = node.description().await.unwrap_or_default();
        if !description.is_empty() {
            reads.push(format!(
                "description-length={}",
                description.chars().count()
            ));
        }
        format!(
            "; {}",
            combo::value_evidence(&inspected.role, &name, &inspected.interfaces, &reads)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{ValueReads, value_shows};

    #[test]
    fn a_text_entry_with_a_non_empty_related_label_does_not_pass_an_empty_expectation() {
        let stale = ValueReads {
            own_text: Some("stale input".to_owned()),
            description: Some(String::new()),
            channel_texts: vec!["Source text".to_owned(), "Clear input".to_owned()],
            displayed: "Source text Clear input".to_owned(),
            ..ValueReads::default()
        };
        assert!(!value_shows("text", &stale, ""));
    }

    #[test]
    fn a_text_entry_passes_only_on_its_own_contents() {
        let filled = ValueReads {
            own_text: Some("Hola mundo".to_owned()),
            ..ValueReads::default()
        };
        assert!(value_shows("text", &filled, "Hola mundo"));
        assert!(!value_shows("text", &filled, "Hola"));
        let emptied = ValueReads {
            own_text: Some(String::new()),
            channel_texts: vec![String::new()],
            ..ValueReads::default()
        };
        assert!(value_shows("text", &emptied, ""));
    }

    #[test]
    fn a_selector_falls_back_to_its_displayed_option_when_own_text_disagrees() {
        let selector = ValueReads {
            own_text: Some("Target language".to_owned()),
            channel_texts: vec!["Spanish".to_owned()],
            ..ValueReads::default()
        };
        assert!(value_shows("toggle button", &selector, "Spanish"));
    }

    #[test]
    fn a_row_shows_its_value_from_label_channels_only_for_label_roles() {
        let row = ValueReads {
            channel_texts: vec!["No file selected".to_owned()],
            ..ValueReads::default()
        };
        assert!(value_shows("list item", &row, "No file selected"));
        assert!(value_shows("combo box", &row, "No file selected"));
        assert!(!value_shows("button", &row, "No file selected"));
    }

    #[test]
    fn a_button_announces_a_non_empty_value_through_its_description() {
        let copied = ValueReads {
            description: Some("Copied".to_owned()),
            ..ValueReads::default()
        };
        assert!(value_shows("button", &copied, "Copied"));
        assert!(!value_shows("button", &copied, ""));
    }

    #[test]
    fn a_number_reads_the_value_interface_before_any_text() {
        let spinner = ValueReads {
            numeric: Some("350".to_owned()),
            own_text: Some("350 milliseconds".to_owned()),
            ..ValueReads::default()
        };
        assert!(value_shows("spin button", &spinner, "350"));
        assert!(!value_shows("spin button", &spinner, "500"));
    }
}
