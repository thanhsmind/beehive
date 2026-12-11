use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

const DEFAULT_BASE: &str = "https://api.osv.dev";
const BASE_ENV: &str = "BEE_SUPPLY_CHAIN_OSV_BASE";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    pub ecosystem: &'static str,
    pub name: String,
    pub version: Option<String>,
}

pub trait OsvClient {
    fn query_batch(&self, queries: &[Query]) -> Option<Vec<Vec<String>>>;
}

pub struct CurlClient;

impl OsvClient for CurlClient {
    fn query_batch(&self, queries: &[Query]) -> Option<Vec<Vec<String>>> {
        let base = std::env::var(BASE_ENV)
            .ok()
            .filter(|v| !v.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_BASE.to_string());
        let url = format!("{}/v1/querybatch", base.trim_end_matches('/'));
        let body = request_body(queries).to_string();
        let mut child = Command::new("curl")
            .args(["-sS", "--max-time", "4", "-H", "Content-Type: application/json", "--data-binary", "@-"])
            .arg(&url)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        child.stdin.take()?.write_all(body.as_bytes()).ok()?;
        let output = child.wait_with_output().ok()?;
        if !output.status.success() {
            return None;
        }
        parse_response(&String::from_utf8_lossy(&output.stdout), queries.len())
    }
}

pub fn request_body(queries: &[Query]) -> Value {
    let entries: Vec<Value> = queries
        .iter()
        .map(|q| {
            let mut entry = json!({"package": {"name": q.name, "ecosystem": q.ecosystem}});
            if let Some(version) = &q.version {
                entry["version"] = Value::String(version.clone());
            }
            entry
        })
        .collect();
    json!({"queries": entries})
}

pub fn parse_response(text: &str, expected: usize) -> Option<Vec<Vec<String>>> {
    let value: Value = serde_json::from_str(text).ok()?;
    let results = value.get("results")?.as_array()?;
    if results.len() != expected {
        return None;
    }
    Some(
        results
            .iter()
            .map(|result| {
                result
                    .get("vulns")
                    .and_then(Value::as_array)
                    .map(|vulns| {
                        vulns
                            .iter()
                            .filter_map(|v| v.get("id").and_then(Value::as_str).map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default()
            })
            .collect(),
    )
}
