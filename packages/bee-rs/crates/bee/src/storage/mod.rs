pub(crate) mod audit;
pub(crate) mod cache;
pub(crate) mod charge;
pub(crate) mod growth;
pub(crate) mod limits;
pub(crate) mod logs;
pub(crate) mod reclaim;
pub(crate) mod record;
pub(crate) mod run;
pub(crate) mod shared;
pub(crate) mod status;
pub(crate) mod store;

pub(crate) use limits::Limits;
pub(crate) use store::Store;

#[derive(Debug, Clone)]
pub(crate) struct Refusal {
    pub(crate) kind: &'static str,
    pub(crate) message: String,
}

impl Refusal {
    pub(crate) fn new(kind: &'static str, message: impl Into<String>) -> Refusal {
        Refusal { kind, message: message.into() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Feature(String);

impl Feature {
    pub(crate) fn parse(name: &str) -> Result<Feature, Refusal> {
        let starts = name.starts_with(|c: char| c.is_ascii_alphanumeric());
        let safe = name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
        if !starts || !safe || name.len() > 100 || name.contains("..") || name.ends_with('.') {
            return Err(Refusal::new("bad_feature", format!("`{name}` is not one safe feature name: letters, digits, `.`, `_` and `-`, and it starts with a letter or a digit")));
        }
        Ok(Feature(name.to_string()))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct KeepPath(String);

impl KeepPath {
    pub(crate) fn parse(path: &str) -> Result<KeepPath, Refusal> {
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty() && *part != ".").collect();
        if path.starts_with('/') || path.contains('\\') || path.contains(':') || parts.is_empty() || parts.contains(&"..") {
            return Err(Refusal::new("bad_keep", format!("`{path}` is not a relative path inside data/")));
        }
        Ok(KeepPath(parts.join("/")))
    }

    pub(crate) fn as_str(&self) -> &str {
        &self.0
    }
}
