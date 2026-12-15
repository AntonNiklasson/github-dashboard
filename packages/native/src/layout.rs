//! PR card layout: rows of elements, loaded from `assets/card_layout.json`.
//! The playground edits this file; commit it to change the card.
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Element {
    Repo,
    Number,
    Author,
    Title,
    Branch,
    Diff,
    Comments,
    Review,
    Ci,
    Conflict,
    Queued,
    AutoMerge,
    Draft,
    Updated,
}

impl Element {
    pub const ALL: [Element; 14] = [
        Element::Repo,
        Element::Number,
        Element::Author,
        Element::Title,
        Element::Branch,
        Element::Diff,
        Element::Comments,
        Element::Review,
        Element::Ci,
        Element::Conflict,
        Element::Queued,
        Element::AutoMerge,
        Element::Draft,
        Element::Updated,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Element::Repo => "repo",
            Element::Number => "#number",
            Element::Author => "@author",
            Element::Title => "title",
            Element::Branch => "branch",
            Element::Diff => "+/−",
            Element::Comments => "comments",
            Element::Review => "review",
            Element::Ci => "CI",
            Element::Conflict => "conflict",
            Element::Queued => "queued",
            Element::AutoMerge => "auto-merge",
            Element::Draft => "draft",
            Element::Updated => "updated",
        }
    }
}

/// One card line: `left` elements flow from the left edge, `right` hug the right edge.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Row {
    pub left: Vec<Element>,
    pub right: Vec<Element>,
}
impl Row {
    pub fn side_mut(&mut self, right: bool) -> &mut Vec<Element> {
        if right {
            &mut self.right
        } else {
            &mut self.left
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Layout {
    pub rows: Vec<Row>,
    /// Elements that grow to fill their row's free space.
    #[serde(default)]
    pub grow: Vec<Element>,
}

const SOURCE: &str = include_str!("../assets/card_layout.json");

impl Layout {
    /// Elements not placed in any row; they are hidden on the card.
    pub fn hidden(&self) -> Vec<Element> {
        Element::ALL
            .into_iter()
            .filter(|e| {
                !self
                    .rows
                    .iter()
                    .any(|r| r.left.contains(e) || r.right.contains(e))
            })
            .collect()
    }
    pub fn to_json(&self) -> String {
        let rows: Vec<String> = self
            .rows
            .iter()
            .map(|r| {
                let list = |side: &[Element]| {
                    let names: Vec<String> = side
                        .iter()
                        .map(|e| serde_json::to_string(e).unwrap_or_default())
                        .collect();
                    format!("[{}]", names.join(", "))
                };
                format!(
                    "    {{ \"left\": {}, \"right\": {} }}",
                    list(&r.left),
                    list(&r.right)
                )
            })
            .collect();
        let grow: Vec<String> = self
            .grow
            .iter()
            .map(|e| serde_json::to_string(e).unwrap_or_default())
            .collect();
        format!(
            "{{\n  \"rows\": [\n{}\n  ],\n  \"grow\": [{}]\n}}\n",
            rows.join(",\n"),
            grow.join(", ")
        )
    }
    /// Path of the layout file in the source tree, for the playground's Save.
    pub fn source_path() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/card_layout.json")
    }
}

/// The compiled-in layout.
pub fn current() -> &'static Layout {
    static LAYOUT: OnceLock<Layout> = OnceLock::new();
    LAYOUT.get_or_init(|| serde_json::from_str(SOURCE).expect("valid card_layout.json"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bundled_layout_parses_and_round_trips() {
        let layout = current();
        assert!(!layout.rows.is_empty());
        assert_eq!(
            &serde_json::from_str::<Layout>(&layout.to_json()).unwrap(),
            layout
        );
        assert_eq!(layout.to_json(), SOURCE);
    }
}
