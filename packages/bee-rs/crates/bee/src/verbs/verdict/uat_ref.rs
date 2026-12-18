use super::decide::Trust;
use super::fields as f;
use serde_json::Value;
use std::path::Path;

const UAT_NOTE: &str = "gate uat set to true by user";

struct UatRef<'a> {
    feature: &'a str,
    row_id: &'a str,
}

fn parse(reference: &str) -> Option<UatRef<'_>> {
    let (feature, row_id) = reference.strip_prefix(f::REF_UAT)?.split_once('#')?;
    (!feature.is_empty() && !row_id.is_empty()).then_some(UatRef { feature, row_id })
}

fn is_user_uat_gate_row(row: &Value, feature: &str) -> bool {
    row.get("kind").and_then(Value::as_str) == Some("gate")
        && row.get("feature").and_then(Value::as_str) == Some(feature)
        && row.get("note").and_then(Value::as_str) == Some(UAT_NOTE)
        && row.get("bypass_level").is_none_or(Value::is_null)
}

pub fn trust(root: &Path, reference: &str) -> Trust {
    let Some(parsed) = parse(reference) else {
        return Trust::Unverified;
    };
    let rows = crate::audit::rows(root, None, None);
    let Some(row) = rows.iter().find(|r| r.get("id").and_then(Value::as_str) == Some(parsed.row_id)) else {
        return Trust::Dangling;
    };
    let recorded = crate::uat::uat_approval_row(root, parsed.feature);
    if is_user_uat_gate_row(row, parsed.feature)
        && crate::uat::uat_gate_approved(root, parsed.feature)
        && recorded.as_deref() == Some(parsed.row_id)
    {
        Trust::StoreOnly
    } else {
        Trust::Unverified
    }
}
