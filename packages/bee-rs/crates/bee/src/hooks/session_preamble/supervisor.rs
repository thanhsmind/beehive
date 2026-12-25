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
