use atspi::proxy::accessible::AccessibleProxy;

use crate::combo;
use crate::coreconfig;
use crate::exec::Session;
use crate::scenario::StepTarget;
use crate::timeouts;
use crate::tree;

impl Session {
    pub async fn expect_value(&self, target: &StepTarget, value: &str) -> Result<(), String> {
        let expected = self.resolved(value);
        let role = target.role.clone();
        let outcome = self
            .retry(timeouts::STEP_TIMEOUT, || async {
                let Some(node) = self.locate_target_visible(target).await else {
                    return Ok(None);
                };
                if role == "textbox" {
                    return self.textbox_matches(&node, &expected).await;
                }
                if role == "combobox" {
                    return Ok(self.combo_shows(&node, &expected).await?.then_some(()));
                }
                let displayed = self.tree.displayed_text(&node).await;
                Ok(tree::exact_text_matches(&displayed, &expected).then_some(()))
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

    pub async fn expect_saved_setting(&self, key: &str, expected: &str) -> Result<(), String> {
        let wanted = self.resolved(expected);
        let outcome = self
            .retry(timeouts::STEP_TIMEOUT, || async {
                let actual = coreconfig::saved_setting(&self.xdg_dir, key)?;
                Ok(tree::exact_text_matches(&actual, &wanted).then_some(()))
            })
            .await;
        match outcome {
            Ok(()) => Ok(()),
            Err(reason) => {
                let note = match coreconfig::saved_setting(&self.xdg_dir, key) {
                    Ok(actual) => format!("saved-length={}", actual.chars().count()),
                    Err(error) => error,
                };
                Err(format!(
                    "saved setting check at {key} failed: {reason}; {note}"
                ))
            }
        }
    }

    async fn textbox_matches(
        &self,
        node: &AccessibleProxy<'static>,
        expected: &str,
    ) -> Result<Option<()>, String> {
        let inspected = tree::inspect(node).await?;
        if inspected.interfaces.iter().any(|iface| iface == "Value")
            && expected.parse::<f64>().is_ok()
        {
            let value = tree::numeric_value(node).await?;
            return Ok((value.to_string() == expected).then_some(()));
        }
        if inspected.interfaces.iter().any(|iface| iface == "Text") {
            return Ok((tree::text_content(node).await? == expected).then_some(()));
        }
        let description = node.description().await.unwrap_or_default();
        if !expected.is_empty() && tree::exact_text_matches(&description, expected) {
            return Ok(Some(()));
        }
        let labels = self.tree.own_label_texts(node).await;
        if combo::exact_any(&labels, expected) {
            return Ok(Some(()));
        }
        let displayed = self.tree.displayed_text(node).await;
        Ok(tree::exact_text_matches(&displayed, expected).then_some(()))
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
