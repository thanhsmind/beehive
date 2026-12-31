use std::path::Path;
use std::process::ExitCode;

const TEMPLATE_SUFFIX: &str = ".md.tmpl";

pub(super) fn run() -> Option<ExitCode> {
    let root = super::bee_source_root()?;
    Some(match render_all(&root) {
        Ok(written) => {
            for rel in written {
                println!("WROTE {rel}");
            }
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("bee dev regen: codex agents: {message}");
            ExitCode::FAILURE
        }
    })
}

fn render_all(root: &Path) -> Result<Vec<String>, String> {
    let source = root.join("packages").join("bee").join("agents");
    let target = root.join(".codex").join("agents");
    let mut stems = Vec::new();
    for entry in std::fs::read_dir(&source).map_err(|e| format!("cannot read {}: {e}", source.display()))? {
        let entry = entry.map_err(|e| format!("cannot read {}: {e}", source.display()))?;
        if let Some(stem) = entry.file_name().to_str().and_then(|n| n.strip_suffix(TEMPLATE_SUFFIX)) {
            stems.push(stem.to_string());
        }
    }
    stems.sort();

    let mut rendered = Vec::new();
    for stem in stems {
        let file = source.join(format!("{stem}{TEMPLATE_SUFFIX}"));
        let text = std::fs::read_to_string(&file).map_err(|e| format!("cannot read {}: {e}", file.display()))?;
        let toml = render(&text).map_err(|why| format!("{}: {why}", file.display()))?;
        rendered.push((format!("{stem}.toml"), toml));
    }

    std::fs::create_dir_all(&target).map_err(|e| format!("cannot create {}: {e}", target.display()))?;
    let mut written = Vec::new();
    for (name, toml) in rendered {
        let file = target.join(&name);
        if std::fs::read(&file).is_ok_and(|old| old == toml.as_bytes()) {
            continue;
        }
        std::fs::write(&file, toml).map_err(|e| format!("cannot write {}: {e}", file.display()))?;
        written.push(format!(".codex/agents/{name}"));
    }
    Ok(written)
}

fn render(template: &str) -> Result<String, String> {
    let (front, body) = crate::textutil::split_frontmatter(template);
    let field = |key: &str| {
        front
            .lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| format!("the frontmatter has no `{key}`"))
    };
    let name = field("name")?;
    let description = field("description")?;
    let body = body.trim_matches('\n');
    if body.contains('\\') || body.contains("\"\"\"") {
        return Err("the body holds a backslash or three double quotes, which the TOML string cannot carry".to_string());
    }
    Ok(format!(
        "name = {}\ndescription = {}\ndeveloper_instructions = \"\"\"\n{body}\"\"\"\n",
        basic_string(name),
        basic_string(description),
    ))
}

fn basic_string(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
