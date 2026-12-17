use crate::hooks::session_role::{Board, BoardAsk, BoardRequest, HUB_BEE};
use crate::version::BEE_VERSION;

const ROW_CAP: usize = 20;

const SUPERVISOR_DOCTRINE_LINE: &str = "Supervisor session: read .bee/playbooks/supervisor.md in full now; do not read .bee/LEADER.md. Route every request that writes anything to a leader through waggledance; answer questions with read-only reads.";

const BOARD_SOURCE_LINE: &str =
    "Board source: waggledance board — re-read it before you report, never from memory.";

const BEE_DOCTRINE_LINE: &str = "Supervisor session: read .bee/playbooks/project-supervisor.md in full now; do not read .bee/LEADER.md. Route every request that writes anything to a leader through bee lead dispatch; answer questions with read-only reads.";

const BEE_BOARD_SOURCE_LINE: &str =
    "Board source: bee lead board — re-read it before you report, never from memory.";

const BEE_OPT_OUT_LINE: &str = "To build in this session instead, set human_session_role = \"leader\" in .bee/config.json and start a new session.";

fn push_rows<T>(
    out: &mut Vec<String>,
    heading: String,
    rows: &[T],
    board_command: &str,
    render: impl Fn(&T) -> String,
) {
    out.push(heading);
    if rows.is_empty() {
        out.push("- none".to_string());
        return;
    }
    out.extend(rows.iter().take(ROW_CAP).map(render));
    if rows.len() > ROW_CAP {
        out.push(format!("- +{} more — run `{board_command}`", rows.len() - ROW_CAP));
    }
}

fn or_dash(s: &str) -> &str {
    if s.is_empty() {
        "-"
    } else {
        s
    }
}

fn request_row(r: &BoardRequest) -> String {
    format!(
        "- {} | {} | {} | {} | {}",
        or_dash(&r.corr),
        or_dash(&r.run_id),
        or_dash(&r.project_id),
        or_dash(&r.status),
        r.summary
    )
}

fn ask_row(a: &BoardAsk) -> String {
    format!(
        "- [{}] {} | {} | {} — answer: {}",
        a.kind,
        or_dash(&a.corr),
        or_dash(&a.project_id),
        a.summary,
        a.answer_with
    )
}

pub(crate) fn build_supervisor_preamble(onboarding_line: &str, board: &Board) -> String {
    let bee_hub = board.hub == HUB_BEE;
    let (doctrine, board_command, source_line) = if bee_hub {
        (BEE_DOCTRINE_LINE, "bee lead board", BEE_BOARD_SOURCE_LINE)
    } else {
        (SUPERVISOR_DOCTRINE_LINE, "waggledance board", BOARD_SOURCE_LINE)
    };
    let mut lines = vec![
        format!("## bee v{BEE_VERSION}"),
        onboarding_line.to_string(),
        doctrine.to_string(),
        format!("- Project: {}", board.project_id.as_deref().unwrap_or_default()),
        "### Supervisor board".to_string(),
    ];
    push_rows(
        &mut lines,
        format!("Open requests ({}):", board.requests.len()),
        &board.requests,
        board_command,
        request_row,
    );
    push_rows(
        &mut lines,
        format!("Asks waiting on the human ({}):", board.asks.len()),
        &board.asks,
        board_command,
        ask_row,
    );
    lines.push(source_line.to_string());
    if bee_hub {
        lines.push(BEE_OPT_OUT_LINE.to_string());
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(requests: usize, asks: usize) -> Board {
        Board {
            role: "supervisor".into(),
            project_id: Some("beehive".into()),
            requests: (0..requests)
                .map(|i| BoardRequest {
                    corr: format!("c{i}"),
                    run_id: format!("r{i}"),
                    project_id: "beehive".into(),
                    summary: format!("do {i}"),
                    status: "running".into(),
                    updated_at: String::new(),
                })
                .collect(),
            asks: (0..asks)
                .map(|i| BoardAsk {
                    corr: format!("c{i}"),
                    project_id: "beehive".into(),
                    kind: "question".into(),
                    summary: format!("which {i}?"),
                    answer_with: format!("waggledance task c{i} reply --text <answer>"),
                    ..BoardAsk::default()
                })
                .collect(),
            ..Board::default()
        }
    }

    fn bee_board(requests: usize, asks: usize) -> Board {
        Board { hub: "bee".into(), ..board(requests, asks) }
    }

    #[test]
    fn the_bee_hub_preamble_names_its_playbook_board_and_opt_out() {
        let text = build_supervisor_preamble("- Onboarding: ok", &bee_board(1, 1));
        assert!(text.contains(".bee/playbooks/project-supervisor.md"), "{text}");
        assert!(text.contains("bee lead dispatch"), "{text}");
        assert!(text.contains("Board source: bee lead board"), "{text}");
        assert!(text.ends_with("human_session_role = \"leader\" in .bee/config.json and start a new session."), "{text}");
        assert_eq!(text.matches("human_session_role").count(), 1);
        assert!(!text.contains(".bee/playbooks/supervisor.md"), "{text}");
        assert!(!text.contains("waggledance board"), "{text}");
    }

    #[test]
    fn the_bee_hub_names_its_own_board_for_the_rows_it_cuts() {
        let text = build_supervisor_preamble("- Onboarding: ok", &bee_board(21, 0));
        assert!(text.contains("- +1 more — run `bee lead board`"), "{text}");
    }

    #[test]
    fn the_waggledance_hub_text_carries_no_bee_line() {
        let text = build_supervisor_preamble("- Onboarding: ok", &Board { hub: "waggledance".into(), ..board(0, 0) });
        assert_eq!(text, build_supervisor_preamble("- Onboarding: ok", &board(0, 0)));
        assert!(!text.contains("bee lead"), "{text}");
        assert!(!text.contains("human_session_role"), "{text}");
    }

    #[test]
    fn a_null_corr_renders_as_a_dash() {
        let mut b = board(1, 1);
        b.requests[0].corr.clear();
        b.asks[0].corr.clear();
        let text = build_supervisor_preamble("- Onboarding: ok", &b);
        assert!(text.contains("\n- - | r0 | beehive | running | do 0\n"), "{text}");
        assert!(text.contains("- [question] - | beehive | which 0?"), "{text}");
    }

    #[test]
    fn a_real_shaped_board_with_null_corr_renders_a_dash() {
        let json = r#"{"role":"supervisor","project_id":"beehive","run_id":null,"requests":[{"corr":"sup-1","run_id":"run-1","project_id":"waggledance","summary":"Finish the open items","status":"working","updated_at":"2026-12-09T07:52:42.757786626Z"},{"corr":null,"run_id":"run-2","project_id":"goglbe-tools","summary":"Close the approved lanes","status":"working","updated_at":"2026-10-10T09:00:14.604762446Z"}],"asks":[{"id":"q-142","corr":null,"run_id":"run-3","project_id":"agent-works","kind":"question","summary":"Which path should the guard allow","req_id":null,"sent_at":"2026-11-17T05:53:49.960240153Z","answer_with":"waggledance task t-cff974 reply --text \"<answer>\""}]}"#;
        let b: Board = serde_json::from_str(json).unwrap();
        let text = build_supervisor_preamble("- Onboarding: ok", &b);
        assert!(text.contains("\n- sup-1 | run-1 | waggledance | working | Finish the open items\n"), "{text}");
        assert!(text.contains("\n- - | run-2 | goglbe-tools | working | Close the approved lanes\n"), "{text}");
        assert!(text.contains("- [question] - | agent-works | Which path should the guard allow"), "{text}");
    }

    #[test]
    fn an_empty_board_says_none_twice() {
        let text = build_supervisor_preamble("- Onboarding: ok", &board(0, 0));
        let expected = format!(
            "## bee v{BEE_VERSION}\n- Onboarding: ok\n{SUPERVISOR_DOCTRINE_LINE}\n- Project: beehive\n### Supervisor board\nOpen requests (0):\n- none\nAsks waiting on the human (0):\n- none\n{BOARD_SOURCE_LINE}"
        );
        assert_eq!(text, expected);
    }

    #[test]
    fn a_full_board_lists_every_request_and_ask() {
        let text = build_supervisor_preamble("- Onboarding: ok", &board(2, 1));
        assert!(text.contains("Open requests (2):\n- c0 | r0 | beehive | running | do 0\n- c1 | r1 | beehive | running | do 1\n"), "{text}");
        assert!(text.contains("Asks waiting on the human (1):\n- [question] c0 | beehive | which 0? — answer: waggledance task c0 reply --text <answer>\n"), "{text}");
        assert!(text.contains(".bee/playbooks/supervisor.md"));
        assert!(!text.contains("more —"));
        assert!(text.ends_with(BOARD_SOURCE_LINE));
    }

    #[test]
    fn more_than_twenty_rows_name_the_rest() {
        let text = build_supervisor_preamble("- Onboarding: ok", &board(23, 21));
        assert!(text.contains("- c19 | r19"));
        assert!(!text.contains("- c20 | r20"));
        assert!(text.contains("Open requests (23):"));
        assert!(text.contains("- +3 more — run `waggledance board`"));
        assert!(text.contains("Asks waiting on the human (21):"));
        assert!(text.contains("- +1 more — run `waggledance board`"));
    }

    #[test]
    fn exactly_twenty_rows_name_no_remainder() {
        let text = build_supervisor_preamble("- Onboarding: ok", &board(20, 20));
        assert!(!text.contains("more —"));
    }
}
