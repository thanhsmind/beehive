use super::{
    activity, herding_worker_marker_set, marker_short_circuits, emit_undecidable, model_guard, state_sync,
    supply_chain, tools_logger, worker_guard, write_guard, Outcome, Reply,
};
use serde_json::{Map, Value};

pub(crate) const WRITE_GUARD_MATCHER: &str = "Edit|Write|MultiEdit|Bash|Read|Glob|Grep|AskUserQuestion";
pub(crate) const MODEL_GUARD_MATCHER: &str = "Agent|Task";
pub(crate) const WORKER_GUARD_MATCHER: &str =
    "Edit|Write|MultiEdit|NotebookEdit|Bash|Monitor|EnterWorktree|ExitWorktree|mcp__.*";
pub(crate) const STATE_SYNC_MATCHER: &str = "update_plan|TaskCreate|TaskUpdate|TodoWrite";
const SUPPLY_CHAIN_MATCHER: &str = "Bash";
const EVERY_TOOL: &str = "";

#[derive(Clone, Copy)]
pub(crate) enum Phase {
    PreTool,
    PostTool,
}

impl Phase {
    pub(crate) fn of_hook(name: &str) -> Option<Phase> {
        match name {
            "pre-tool" => Some(Phase::PreTool),
            "post-tool" => Some(Phase::PostTool),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Phase::PreTool => "pre-tool",
            Phase::PostTool => "post-tool",
        }
    }

    fn lanes(self) -> &'static [Lane] {
        match self {
            Phase::PreTool => &[
                &[(Part::WriteGuard, WRITE_GUARD_MATCHER)],
                &[(Part::ModelGuard, MODEL_GUARD_MATCHER)],
                &[(Part::WorkerGuard, WORKER_GUARD_MATCHER)],
                &[(Part::SupplyChain, SUPPLY_CHAIN_MATCHER)],
                &[(Part::Activity, EVERY_TOOL)],
            ],
            Phase::PostTool => &[
                &[(Part::StateSync, STATE_SYNC_MATCHER), (Part::Activity, EVERY_TOOL)],
                &[(Part::ToolsLogger, EVERY_TOOL)],
                &[(Part::SupplyChain, SUPPLY_CHAIN_MATCHER)],
            ],
        }
    }
}

type Lane = &'static [(Part, &'static str)];

#[derive(Clone, Copy)]
enum Part {
    WriteGuard,
    ModelGuard,
    WorkerGuard,
    Activity,
    StateSync,
    ToolsLogger,
    SupplyChain,
}

impl Part {
    fn name(self) -> &'static str {
        match self {
            Part::WriteGuard => "write-guard",
            Part::ModelGuard => "model-guard",
            Part::WorkerGuard => "worker-guard",
            Part::Activity => "activity",
            Part::StateSync => "state-sync",
            Part::ToolsLogger => "tools-logger",
            Part::SupplyChain => "supply-chain",
        }
    }

    fn reply(self, argv: &[String], stdin: &str) -> Result<Reply, ()> {
        let herded = herding_worker_marker_set();
        match self {
            Part::WriteGuard if herded => write_guard::reply_herded(&[], stdin),
            _ if herded && marker_short_circuits(self.name()) => Ok(Reply::default()),
            Part::WriteGuard => write_guard::reply(argv, stdin),
            Part::ModelGuard => model_guard::reply(argv, stdin),
            Part::WorkerGuard => Ok(worker_guard::reply(stdin)),
            Part::Activity => Ok(activity::reply(argv, stdin)),
            Part::StateSync => silent(state_sync::run(argv, stdin)),
            Part::ToolsLogger => silent(tools_logger::run(argv, stdin)),
            Part::SupplyChain => Ok(supply_chain::reply(stdin)),
        }
    }
}

fn silent(outcome: Outcome) -> Result<Reply, ()> {
    match outcome {
        Outcome::Done(_) => Ok(Reply::default()),
        Outcome::Delegate => Err(()),
    }
}

fn matcher_hits(matcher: &str, tool: &str) -> bool {
    if matcher == EVERY_TOOL {
        return true;
    }
    let exact_list = matcher.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '|');
    matcher.split('|').any(|choice| {
        if exact_list {
            tool == choice
        } else {
            tool.contains(choice.trim_end_matches(".*"))
        }
    })
}

pub(crate) fn run(phase: Phase, argv: &[String], stdin: &str) -> Reply {
    let tool = serde_json::from_str::<Value>(stdin)
        .ok()
        .and_then(|payload| payload.get("tool_name").and_then(Value::as_str).map(str::to_string));
    let hit = |matcher: &str| tool.as_deref().is_none_or(|tool| matcher_hits(matcher, tool));
    let decide = |part: Part| {
        std::panic::catch_unwind(|| part.reply(argv, stdin))
            .ok()
            .and_then(Result::ok)
            .unwrap_or_else(|| emit_undecidable(part.name()))
    };
    let run_lane = |lane: Lane| -> Vec<Reply> {
        lane.iter().filter(|(_, matcher)| hit(matcher)).map(|(part, _)| decide(*part)).collect()
    };
    let lanes: Vec<Lane> = phase
        .lanes()
        .iter()
        .copied()
        .filter(|lane| lane.iter().any(|(_, matcher)| hit(matcher)))
        .collect();
    let Some((first, others)) = lanes.split_first() else {
        return Reply::default();
    };
    let replies = std::thread::scope(|scope| {
        let others: Vec<_> = others.iter().map(|lane| scope.spawn(|| run_lane(lane))).collect();
        let mut replies = run_lane(first);
        for other in others {
            replies.extend(other.join().unwrap_or_else(|_| vec![emit_undecidable(phase.name())]));
        }
        replies
    });
    join(replies)
}

fn join(replies: Vec<Reply>) -> Reply {
    let refused = replies.iter().any(|reply| reply.code == 2);
    let mut joined = Reply::default();
    let mut outputs = Vec::new();
    for reply in replies {
        if !reply.stderr.is_empty() {
            if !joined.stderr.is_empty() && !joined.stderr.ends_with('\n') {
                joined.stderr.push('\n');
            }
            joined.stderr.push_str(&reply.stderr);
        }
        if !reply.stdout.is_empty() {
            outputs.push(reply.stdout);
        }
        joined.code = joined.code.max(reply.code);
    }
    if refused {
        joined.code = 2;
    } else {
        joined.stdout = join_outputs(outputs);
    }
    joined
}

fn join_outputs(mut outputs: Vec<String>) -> String {
    if outputs.len() < 2 {
        return outputs.pop().unwrap_or_default();
    }
    let mut all = Map::new();
    for output in outputs {
        if let Ok(Value::Object(object)) = serde_json::from_str::<Value>(&output) {
            merge_object(&mut all, object);
        }
    }
    crate::jsjson::stringify(&Value::Object(all))
}

fn merge_object(all: &mut Map<String, Value>, next: Map<String, Value>) {
    for (key, value) in next {
        match (all.get_mut(&key), value) {
            (Some(Value::String(held)), Value::String(more))
                if key == "additionalContext" || key == "systemMessage" =>
            {
                held.push('\n');
                held.push_str(&more);
            }
            (Some(Value::Object(held)), Value::Object(more)) if key == "hookSpecificOutput" => {
                merge_object(held, more);
            }
            (_, value) => {
                all.insert(key, value);
            }
        }
    }
}
