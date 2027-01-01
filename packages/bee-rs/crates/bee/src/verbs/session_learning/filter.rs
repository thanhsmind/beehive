use crate::verbs::feedback::{has_injection, has_secret};

const SECRET_KEYS: [&str; 6] = ["password", "passwd", "secret", "token", "api_key", "apikey"];

fn quoted_secret(text: &str) -> bool {
    let flat = text.replace("\\\"", "\"").to_ascii_lowercase().replace("api-key", "api_key");
    SECRET_KEYS.iter().any(|key| {
        flat.match_indices(key).any(|(at, _)| {
            let rest = flat[at + key.len()..].trim_start_matches(|c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-');
            let Some(rest) = rest.strip_prefix(['"', '\'']) else { return false };
            let Some(rest) = rest.trim_start().strip_prefix([':', '=']) else { return false };
            let mut value = rest.trim_start().chars();
            matches!(value.next(), Some('"' | '\'')) && value.next().is_some_and(|c| c != '"' && c != '\'')
        })
    })
}

fn has_email(text: &str) -> bool {
    let local = |c: char| c.is_ascii_alphanumeric() || "._%+-".contains(c);
    let domain = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
    text.match_indices('@').any(|(at, _)| {
        if !text[..at].chars().next_back().is_some_and(local) {
            return false;
        }
        let host: String = text[at + 1..].chars().take_while(|c| domain(*c)).collect();
        let host = host.trim_end_matches(['.', '-']);
        host.rsplit_once('.')
            .is_some_and(|(name, top)| !name.is_empty() && top.len() >= 2 && top.chars().all(|c| c.is_ascii_alphabetic()))
    })
}

fn has_phone(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let starts = chars[i] == '+' || chars[i] == '0';
        let joined = i > 0 && (chars[i - 1].is_alphanumeric() || "._-+/:".contains(chars[i - 1]));
        if !starts || joined {
            i += 1;
            continue;
        }
        let mut digits = String::new();
        let mut end = i + usize::from(chars[i] == '+');
        while end < chars.len() {
            if chars[end].is_ascii_digit() {
                digits.push(chars[end]);
            } else if !(" .-()".contains(chars[end]) && chars.get(end + 1).is_some_and(|c| c.is_ascii_digit() || *c == '(')) {
                break;
            }
            end += 1;
        }
        let bounded = chars.get(end).is_none_or(|c| !c.is_alphanumeric());
        let number = if chars[i] == '+' {
            (9..=15).contains(&digits.len())
        } else {
            (10..=11).contains(&digits.len()) && digits.as_bytes()[1] != b'0'
        };
        if bounded && number {
            return true;
        }
        i = end.max(i + 1);
    }
    false
}

pub(super) fn hit(text: &str, owner: bool) -> Option<&'static str> {
    if has_secret(text) {
        Some("secret")
    } else if quoted_secret(text) {
        Some("quoted_secret")
    } else if has_email(text) {
        Some("email")
    } else if has_phone(text) {
        Some("phone")
    } else if !owner && has_injection(text) {
        Some("injection")
    } else {
        None
    }
}
