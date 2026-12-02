use atspi::proxy::accessible::AccessibleProxy;
use atspi::proxy::proxy_ext::ProxyExt;
use atspi::{RelationType, State};

use crate::exec::Session;
use crate::node::{self, proxy_from_ref, text_content, walk_children};
use crate::tree::{Tree, exact_text_matches, normalize_text};

#[must_use]
pub fn exact_any(candidates: &[String], expected: &str) -> bool {
    candidates
        .iter()
        .any(|candidate| exact_text_matches(candidate, expected))
}

#[must_use]
pub fn texts_excluding_paths(entries: &[(String, String)], excluded: &[String]) -> Vec<String> {
    let mut texts: Vec<String> = Vec::new();
    for (path, text) in entries {
        if excluded.iter().any(|skipped| skipped == path) || texts.iter().any(|kept| kept == text) {
            continue;
        }
        texts.push(text.clone());
    }
    texts
}

#[must_use]
pub fn option_rows(list: &[(String, String)], selected: &[String]) -> Vec<String> {
    list.iter()
        .filter(|(path, _)| selected.iter().any(|chosen| chosen == path))
        .map(|(_, text)| text.clone())
        .collect()
}

impl Session {
    pub async fn combo_shows(
        &self,
        combo: &AccessibleProxy<'static>,
        expected: &str,
    ) -> Result<bool, String> {
        Ok(exact_any(
            &self.tree.candidate_values(combo).await,
            expected,
        ))
    }
}

impl Tree {
    pub async fn candidate_values(&self, combo: &AccessibleProxy<'static>) -> Vec<String> {
        let mut candidates = self.value_label_texts(combo).await;
        candidates.extend(self.relation_texts(combo, RelationType::DescribedBy).await);
        candidates.extend(self.selected_option_texts(combo).await);
        candidates
    }

    pub async fn own_label_texts(&self, combo: &AccessibleProxy<'static>) -> Vec<String> {
        self.label_entries(combo)
            .await
            .into_iter()
            .map(|(_, text)| text)
            .collect()
    }

    async fn value_label_texts(&self, combo: &AccessibleProxy<'static>) -> Vec<String> {
        let titles = self.relation_paths(combo, RelationType::LabelledBy).await;
        texts_excluding_paths(&self.label_entries(combo).await, &titles)
    }

    async fn relation_texts(
        &self,
        combo: &AccessibleProxy<'static>,
        kind: RelationType,
    ) -> Vec<String> {
        let mut texts = Vec::new();
        for target in self.relation_targets(combo, kind).await {
            if let Some(text) = own_text(&target).await {
                texts.push(text);
            }
        }
        texts
    }

    async fn selected_option_texts(&self, combo: &AccessibleProxy<'static>) -> Vec<String> {
        let mut texts = Vec::new();
        for list in self.own_option_lists(combo).await {
            texts.extend(self.selected_row_texts(&list).await);
        }
        texts
    }

    async fn selected_row_texts(&self, list: &AccessibleProxy<'static>) -> Vec<String> {
        let mut rows: Vec<(String, String)> = Vec::new();
        let mut selected: Vec<String> = Vec::new();
        for row in walk_children(list, self.bus()).await {
            let path = node::path_of(&row);
            let Some(text) = self.row_text(&row).await else {
                continue;
            };
            if row
                .get_state()
                .await
                .is_ok_and(|states| states.contains(State::Selected))
            {
                selected.push(path.clone());
            }
            rows.push((path, text));
        }
        let mut texts = option_rows(&rows, &selected);
        texts.extend(self.selection_child_texts(list).await);
        texts
    }

    async fn selection_child_texts(&self, list: &AccessibleProxy<'static>) -> Vec<String> {
        if !node_has_interface(list, "Selection").await {
            return Vec::new();
        }
        let mut texts = Vec::new();
        let Ok(proxies) = list.proxies().await else {
            return texts;
        };
        let Ok(selection) = proxies.selection().await else {
            return texts;
        };
        let Ok(count) = selection.n_selected_children().await else {
            return texts;
        };
        for index in 0..count {
            let Ok(child_ref) = selection.get_selected_child(index).await else {
                continue;
            };
            let Ok(child) = proxy_from_ref(&child_ref, self.bus()).await else {
                continue;
            };
            if let Some(text) = self.row_text(&child).await {
                texts.push(text);
            }
        }
        texts
    }
}

async fn node_has_interface(node: &AccessibleProxy<'_>, wanted: &str) -> bool {
    node.get_interfaces()
        .await
        .is_ok_and(|set| set.iter().any(|iface| format!("{iface:?}") == wanted))
}

async fn own_text(node: &AccessibleProxy<'static>) -> Option<String> {
    let inspected = node::inspect(node).await.ok()?;
    if !inspected.name.is_empty() {
        return Some(inspected.name);
    }
    if inspected.interfaces.iter().any(|iface| iface == "Text") {
        return text_content(node).await.ok();
    }
    None
}

#[must_use]
pub fn value_evidence(role: &str, name: &str, interfaces: &[String], reads: &[String]) -> String {
    format!(
        "evidence: role={role} name={name:?} interfaces=[{}] {}",
        interfaces.join(","),
        normalize_text(&reads.join(" "))
    )
}

#[cfg(test)]
mod tests {
    use super::{exact_any, option_rows, texts_excluding_paths, value_evidence};

    #[test]
    fn exact_any_accepts_only_a_full_candidate_match() {
        let candidates = vec!["Theme Dark".to_owned(), "Dark".to_owned()];
        assert!(exact_any(&candidates, "Dark"));
        assert!(exact_any(&candidates, "  Dark  "));
        assert!(!exact_any(&candidates, "Dark mode"));
        assert!(!exact_any(&candidates, "Theme"));
        assert!(!exact_any(&[], "Dark"));
    }

    #[test]
    fn exact_any_rejects_substrings_of_row_title_and_subtitle() {
        let candidates = vec!["Auto Detect Mode English (United States)".to_owned()];
        assert!(!exact_any(&candidates, "English"));
        assert!(!exact_any(&candidates, "Auto Detect"));
    }

    #[test]
    fn value_evidence_lists_interfaces_and_reads() {
        let line = value_evidence(
            "text",
            "Endpoint URL",
            &["Text".to_owned(), "EditableText".to_owned()],
            &["text-length=24".to_owned(), "editable=true".to_owned()],
        );
        assert!(line.contains("interfaces=[Text,EditableText]"), "{line}");
        assert!(line.contains("text-length=24"), "{line}");
        assert!(line.contains("role=text"), "{line}");
    }

    #[test]
    fn texts_excluding_paths_drops_the_row_title_and_repeats() {
        let entries = vec![
            ("/row/title".to_owned(), "Theme".to_owned()),
            ("/row/value".to_owned(), "Dark".to_owned()),
            ("/row/again".to_owned(), "Dark".to_owned()),
        ];
        assert_eq!(
            texts_excluding_paths(&entries, &["/row/title".to_owned()]),
            vec!["Dark".to_owned()]
        );
    }

    #[test]
    fn texts_excluding_paths_keeps_a_value_that_repeats_the_title_text() {
        let entries = vec![
            ("/row/title".to_owned(), "Auto".to_owned()),
            ("/row/value".to_owned(), "Auto".to_owned()),
        ];
        assert_eq!(
            texts_excluding_paths(&entries, &["/row/title".to_owned()]),
            vec!["Auto".to_owned()]
        );
    }

    #[test]
    fn option_rows_returns_only_selected_row_texts() {
        let rows = vec![
            ("/list/0".to_owned(), "Keep forever".to_owned()),
            ("/list/1".to_owned(), "Last 30 days".to_owned()),
        ];
        assert_eq!(
            option_rows(&rows, &["/list/1".to_owned()]),
            vec!["Last 30 days".to_owned()]
        );
        assert_eq!(option_rows(&rows, &[]), Vec::<String>::new());
    }
}
