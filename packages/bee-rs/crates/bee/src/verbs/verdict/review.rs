use crate::verbs::cells::finish_support::{open_p1_for_cell, read_review_sessions};
use serde_json::Value;
use std::collections::BTreeSet;

const REF_REVIEW: &str = "review:";

pub struct ReviewStore {
    sessions: Vec<Value>,
}

impl ReviewStore {
    pub fn read(root: &std::path::Path) -> ReviewStore {
        ReviewStore { sessions: read_review_sessions(root) }
    }

    pub fn cell_has_open_p1(&self, cell_id: Option<&str>) -> bool {
        cell_id.is_some_and(|id| !open_p1_for_cell(&self.sessions, id, None).is_empty())
    }

    pub fn ref_has_open_p1(&self, evidence_ref: Option<&str>) -> bool {
        let Some(session_id) = evidence_ref.and_then(|r| r.strip_prefix(REF_REVIEW)) else { return false };
        self.sessions.iter().filter(|s| s.get("id").and_then(Value::as_str) == Some(session_id)).any(|session| {
            let cells: BTreeSet<&str> = session
                .get("findings")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|f| f.get("cell").and_then(Value::as_str))
                .collect();
            let one = std::slice::from_ref(session);
            cells.into_iter().any(|cell| !open_p1_for_cell(one, cell, None).is_empty())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn store() -> ReviewStore {
        ReviewStore {
            sessions: vec![
                json!({"id":"s1","findings":[{"id":"a","severity":"P1","cell":"c1"},{"id":"b","severity":"P1","cell":"c2","status":"resolved"},{"id":"c","severity":"P2","cell":"c3"}]}),
                json!({"id":"s2","findings":[{"id":"a","severity":"P1","cell":"c4"}],"decision":{"p1_resolutions":[{"finding":"a","cell":"c9"}]}}),
            ],
        }
    }

    #[test]
    fn verdict_review_an_open_p1_links_by_cell_id() {
        let s = store();
        assert!(s.cell_has_open_p1(Some("c1")));
        assert!(!s.cell_has_open_p1(Some("c2")));
        assert!(!s.cell_has_open_p1(Some("c3")));
        assert!(!s.cell_has_open_p1(Some("c4")));
        assert!(!s.cell_has_open_p1(None));
    }

    #[test]
    fn verdict_review_an_open_p1_links_by_review_evidence_ref() {
        let s = store();
        assert!(s.ref_has_open_p1(Some("review:s1")));
        assert!(!s.ref_has_open_p1(Some("review:s2")));
        assert!(!s.ref_has_open_p1(Some("review:missing")));
        assert!(!s.ref_has_open_p1(Some("artifact:x@y")));
        assert!(!s.ref_has_open_p1(None));
    }
}
