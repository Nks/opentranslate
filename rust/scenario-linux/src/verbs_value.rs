use atspi::proxy::accessible::AccessibleProxy;

use crate::combo;
use crate::exec::Session;
use crate::scenario::StepTarget;
use crate::timeouts;
use crate::tree;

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
        if combo::exact_any(&self.tree.candidate_values(node).await, expected) {
            return Ok(true);
        }
        if let Some(reads) = self.numeric_value_is(node, expected).await? {
            return Ok(reads);
        }
        if let Some(reads) = self.text_value_is(node, expected).await? {
            return Ok(reads);
        }
        if self.description_is(node, expected).await? {
            return Ok(true);
        }
        if combo::exact_any(&self.tree.own_label_texts(node).await, expected) {
            return Ok(true);
        }
        let displayed = self.tree.displayed_text(node).await;
        Ok(tree::exact_text_matches(&displayed, expected))
    }

    async fn numeric_value_is(
        &self,
        node: &AccessibleProxy<'static>,
        expected: &str,
    ) -> Result<Option<bool>, String> {
        if !self.node_has_interface(node, "Value").await? {
            return Ok(None);
        }
        if expected.parse::<f64>().is_err() {
            return Ok(None);
        }
        let value = tree::numeric_value(node).await?;
        Ok(Some(value.to_string() == expected))
    }

    async fn text_value_is(
        &self,
        node: &AccessibleProxy<'static>,
        expected: &str,
    ) -> Result<Option<bool>, String> {
        if !self.node_has_interface(node, "Text").await? {
            return Ok(None);
        }
        let contents = tree::text_content(node).await?;
        Ok(Some(contents == expected))
    }

    async fn description_is(
        &self,
        node: &AccessibleProxy<'static>,
        expected: &str,
    ) -> Result<bool, String> {
        if expected.is_empty() {
            return Ok(false);
        }
        let description = node
            .description()
            .await
            .map_err(|error| format!("description read failed: {error}"))?;
        Ok(tree::exact_text_matches(&description, expected))
    }

    async fn node_has_interface(
        &self,
        node: &AccessibleProxy<'static>,
        wanted: &str,
    ) -> Result<bool, String> {
        let inspected = tree::inspect(node).await?;
        Ok(inspected.interfaces.iter().any(|iface| iface == wanted))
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
