use std::collections::HashMap;

use anyhow::Result;
use ratatui::crossterm::event::KeyCode;
use serde::Deserialize;

const MAX_DEPTH: usize = 32;
const MAX_ROWS: usize = 500;

#[derive(Debug, Deserialize)]
struct Entry {
    id: String,
    title: Option<String>,
    status: Option<String>,
    depth: Option<usize>,
    parent_id: Option<String>,
    edge_from_parent: Option<String>,
    truncated: Option<bool>,
    deduped: Option<bool>,
}

#[derive(Debug)]
struct Row {
    entry: Entry,
    parent: Option<usize>,
    depth: usize,
    end: usize,
    collapsed: bool,
    cycle: bool,
}

#[derive(Debug)]
pub struct Tree {
    rows: Vec<Row>,
    observations: Vec<(String, String)>,
}

pub fn parse(bytes: &[u8], root: &str) -> Result<Tree> {
    let mut entries: Vec<Entry> = super::parse_response(bytes)?;
    if let Some(position) = entries.iter().position(|entry| entry.id == root) {
        let root = entries.remove(position);
        entries.insert(0, root);
    } else {
        entries.insert(
            0,
            Entry {
                id: root.to_owned(),
                title: None,
                status: None,
                depth: Some(0),
                parent_id: None,
                edge_from_parent: None,
                truncated: None,
                deduped: None,
            },
        );
    }

    // Row, depth and cycle limits apply only to rendering. Every returned
    // stored status can still veto work, including repeated identities.
    let observations = entries
        .iter()
        .filter_map(|entry| Some((entry.id.clone(), entry.status.clone()?)))
        .collect();
    if entries.len() > MAX_ROWS {
        entries.truncate(MAX_ROWS);
        entries[0].truncated = Some(true);
    }
    let mut children = vec![Vec::new(); entries.len()];
    let mut parents = vec![0; entries.len()];
    let mut path = vec![0];
    let mut latest = HashMap::from([(root, 0)]);
    for (index, entry) in entries.iter().enumerate().skip(1) {
        if let Some(depth) = entry.depth {
            path.truncate(depth.max(1));
        }
        let parent = entry
            .parent_id
            .as_deref()
            .and_then(|id| {
                path.iter()
                    .rposition(|&ancestor| entries[ancestor].id == id)
                    .map(|position| {
                        path.truncate(position + 1);
                        path[position]
                    })
                    .or_else(|| latest.get(id).copied())
            })
            .unwrap_or_else(|| {
                if entry.depth.is_some() {
                    *path.last().unwrap()
                } else {
                    0
                }
            });
        if path.last() != Some(&parent) {
            path.clear();
            let mut ancestor = parent;
            while ancestor != 0 {
                path.push(ancestor);
                ancestor = parents[ancestor];
            }
            path.push(0);
            path.reverse();
        }
        parents[index] = parent;
        children[parent].push(index);
        path.push(index);
        latest.insert(entry.id.as_str(), index);
    }

    let mut tree = Tree {
        rows: Vec::new(),
        observations,
    };
    let mut entries: Vec<_> = entries.into_iter().map(Some).collect();
    tree.append(&mut entries, &children, 0, None, 0);
    Ok(tree)
}

impl Tree {
    fn append(
        &mut self,
        entries: &mut [Option<Entry>],
        children: &[Vec<usize>],
        source: usize,
        parent: Option<usize>,
        depth: usize,
    ) {
        let mut entry = entries[source].take().expect("each entry has one parent");
        let index = self.rows.len();
        let mut ancestor = parent;
        let mut cycle = false;
        while let Some(previous) = ancestor {
            if self.rows[previous].entry.id == entry.id {
                cycle = true;
                break;
            }
            ancestor = self.rows[previous].parent;
        }
        if depth == MAX_DEPTH && !children[source].is_empty() {
            entry.truncated = Some(true);
        }
        self.rows.push(Row {
            entry,
            parent,
            depth,
            end: index + 1,
            collapsed: false,
            cycle,
        });

        if depth < MAX_DEPTH && !cycle {
            for &child in &children[source] {
                if self.rows.len() == MAX_ROWS {
                    self.rows[index].entry.truncated = Some(true);
                    break;
                }
                self.append(entries, children, child, Some(index), depth + 1);
            }
        }
        self.rows[index].end = self.rows.len();
    }

    fn visible(&self) -> impl Iterator<Item = usize> + '_ {
        let mut next = 0;
        std::iter::from_fn(move || {
            let index = next;
            let row = self.rows.get(index)?;
            next = if row.collapsed { row.end } else { index + 1 };
            Some(index)
        })
    }

    pub(crate) fn take_statuses(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.observations)
    }

    pub fn rows(&self) -> Vec<String> {
        self.visible()
            .map(|index| {
                let row = &self.rows[index];
                let entry = &row.entry;
                let marker = if row.end == index + 1 {
                    "·"
                } else if row.collapsed {
                    "▸"
                } else {
                    "▾"
                };
                let mut label = format!("{}{marker} {}", "  ".repeat(row.depth), entry.id);
                if let Some(status) = &entry.status {
                    label.push_str(&format!(" [{status}]"));
                }
                if let Some(title) = &entry.title {
                    label.push_str(&format!(" {title}"));
                }
                if let Some(edge) = &entry.edge_from_parent {
                    label.push_str(&format!(" ({edge})"));
                }
                if row.cycle {
                    label.push_str(" [cycle]");
                } else if entry.deduped == Some(true) {
                    label.push_str(" [deduped]");
                }
                if entry.truncated == Some(true) {
                    label.push_str(" [truncated]");
                }
                label
            })
            .collect()
    }

    pub fn key(&mut self, index: &mut usize, key: KeyCode) -> Option<String> {
        let selected = self.visible().nth(*index)?;
        let row = &self.rows[selected];
        let has_children = row.end > selected + 1;
        let target = match key {
            KeyCode::Left if has_children && !row.collapsed => {
                self.rows[selected].collapsed = true;
                return None;
            }
            KeyCode::Left => row.parent?,
            KeyCode::Right if has_children && row.collapsed => {
                self.rows[selected].collapsed = false;
                return None;
            }
            KeyCode::Right if has_children => selected + 1,
            KeyCode::Enter => {
                if (row.cycle || row.entry.deduped == Some(true))
                    && let Some(first) = self
                        .rows
                        .iter()
                        .position(|other| other.entry.id == row.entry.id)
                    && first != selected
                {
                    first
                } else {
                    return Some(row.entry.id.clone());
                }
            }
            _ => return None,
        };

        let mut ancestor = self.rows[target].parent;
        while let Some(previous) = ancestor {
            self.rows[previous].collapsed = false;
            ancestor = self.rows[previous].parent;
        }
        *index = self.visible().position(|visible| visible == target)?;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn legacy_depth_and_missing_parent_keep_rows_navigable() {
        let mut tree = parse(
            br#"[
                {"id":"root","title":"Root","status":"open"},
                {"id":"a","depth":1},
                {"id":"b","depth":2,"parent_id":"missing"},
                {"id":"c","depth":1,"edge_from_parent":"blocks","truncated":true}
            ]"#,
            "root",
        )
        .unwrap();
        assert_eq!(
            tree.rows(),
            [
                "▾ root [open] Root",
                "  ▾ a",
                "    · b",
                "  · c (blocks) [truncated]"
            ]
        );
        let mut index = 1;
        assert_eq!(tree.key(&mut index, KeyCode::Left), None);
        assert_eq!(tree.rows().len(), 3);
        assert_eq!(tree.key(&mut index, KeyCode::Right), None);
        assert_eq!(tree.key(&mut index, KeyCode::Right), None);
        assert_eq!(index, 2);
        assert_eq!(tree.key(&mut index, KeyCode::Enter).as_deref(), Some("b"));
        assert_eq!(tree.key(&mut index, KeyCode::Left), None);
        assert_eq!(index, 1);
    }

    #[test]
    fn deduped_occurrence_reopens_the_first_path_and_cycles_are_leaves() {
        let mut tree = parse(
            br#"{"schema_version":1,"data":[
                {"id":"root"},
                {"id":"a","parent_id":"root"},
                {"id":"shared","parent_id":"a"},
                {"id":"root","parent_id":"shared"},
                {"id":"b","parent_id":"root","depth":1},
                {"id":"shared","parent_id":"b","deduped":true}
            ]}"#,
            "root",
        )
        .unwrap();
        assert!(tree.rows()[3].ends_with("[cycle]"));
        let mut index = 3;
        assert_eq!(tree.key(&mut index, KeyCode::Enter), None);
        assert_eq!(index, 0);
        index = 1;
        tree.key(&mut index, KeyCode::Left);
        index = 3;
        assert_eq!(tree.key(&mut index, KeyCode::Enter), None);
        assert_eq!(index, 2);
        assert_eq!(tree.rows().len(), 6);
        assert_eq!(
            tree.key(&mut index, KeyCode::Enter).as_deref(),
            Some("shared")
        );
    }

    #[test]
    fn limits_depth_and_visible_rows() {
        let mut entries = vec![json!({"id":"root","depth":0})];
        entries
            .extend((1..=MAX_DEPTH + 2).map(|depth| json!({"id":depth.to_string(),"depth":depth})));
        let tree = parse(&serde_json::to_vec(&entries).unwrap(), "root").unwrap();
        assert_eq!(tree.rows().len(), MAX_DEPTH + 1);
        assert!(tree.rows()[MAX_DEPTH].ends_with("[truncated]"));

        entries.truncate(1);
        entries.extend((1..=MAX_ROWS).map(|index| json!({"id":index.to_string(),"depth":1})));
        let tree = parse(&serde_json::to_vec(&entries).unwrap(), "root").unwrap();
        assert_eq!(tree.rows().len(), MAX_ROWS);
        assert!(tree.rows()[0].ends_with("[truncated]"));
    }

    #[test]
    fn observations_survive_depth_cycle_and_row_limits() {
        let mut entries = vec![
            json!({"id":"root","depth":0}),
            json!({"id":"root","depth":1}),
            json!({"id":"cycle-child","depth":2,"status":"closed"}),
        ];
        entries.extend((1..=MAX_DEPTH).map(|d| json!({"id":d.to_string(),"depth":d})));
        entries.push(json!({"id":"deep","depth":MAX_DEPTH+1,"status":"deferred"}));
        entries.extend((0..MAX_ROWS).map(|i| json!({"id":format!("pad-{i}"),"depth":1})));
        entries.push(json!({"id":"late","depth":1,"status":"blocked"}));
        let mut tree = parse(&serde_json::to_vec(&entries).unwrap(), "root").unwrap();
        let rows = tree.rows().join("\n");
        let observations = tree.take_statuses();
        for (id, status) in [
            ("cycle-child", "closed"),
            ("deep", "deferred"),
            ("late", "blocked"),
        ] {
            assert!(!rows.contains(id));
            assert!(observations.contains(&(id.to_owned(), status.to_owned())));
        }
    }

    #[test]
    fn rejects_error_and_incompatible_envelopes() {
        assert!(parse(br#"{"error":"unavailable"}"#, "root").is_err());
        assert!(parse(br#"{"schema_version":2,"data":[]}"#, "root").is_err());
    }

    #[test]
    fn alternate_paths_keep_their_own_children() {
        let tree = parse(
            br#"[
                {"id":"a","depth":1},
                {"id":"shared","depth":2},
                {"id":"first","parent_id":"shared"},
                {"id":"b","depth":1},
                {"id":"shared","depth":2},
                {"id":"second","parent_id":"shared"}
            ]"#,
            "root",
        )
        .unwrap();
        assert_eq!(
            tree.rows(),
            [
                "▾ root",
                "  ▾ a",
                "    ▾ shared",
                "      · first",
                "  ▾ b",
                "    ▾ shared",
                "      · second",
            ]
        );
    }
}
