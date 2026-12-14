//! Scrubs secrets and personal home paths from text that is about to be written into a repository.

const REDACTED: &str = "[REDACTED]";

const TOKEN_PREFIXES: &[&str] = &[
    "sk-",
    "ghp_",
    "gho_",
    "ghs_",
    "ghu_",
    "github_pat_",
    "glpat-",
    "xoxa-",
    "xoxb-",
    "xoxp-",
    "AKIA",
    "ASIA",
    "AIza",
    "ya29.",
    "eyJ",
    "npm_",
];

/// Variable or field names whose value is a credential (matched as a case-insensitive suffix).
const SECRET_NAMES: &[&str] = &[
    "token",
    "secret",
    "password",
    "passwd",
    "api_key",
    "apikey",
    "access_key",
    "private_key",
    "authorization",
];

/// Returns `text` with credentials replaced by `[REDACTED]` and home directories by `~`.
pub fn redact_sensitive(text: &str) -> String {
    let lines = redact_key_blocks(text);
    let redacted: Vec<String> = lines
        .iter()
        .map(|line| {
            let line = redact_home_paths(line);
            let line = redact_url_credentials(&line);
            redact_words(&line)
        })
        .collect();
    redacted.join("\n")
}

/// Collapses PEM private key blocks, including ones truncated at either end of a capture.
fn redact_key_blocks(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut inside = false;
    for line in text.split('\n') {
        let marker = line.contains("PRIVATE KEY-----");
        if marker && line.contains("-----BEGIN") {
            inside = true;
            out.push(REDACTED.to_string());
        } else if marker && line.contains("-----END") {
            if !inside {
                out.clear();
                out.push(REDACTED.to_string());
            }
            inside = false;
        } else if !inside {
            out.push(line.to_string());
        }
    }
    out
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-'
}

fn redact_home_paths(line: &str) -> String {
    let mut out = line.to_string();
    for root in ["/Users/", "/home/"] {
        let mut from = 0;
        while let Some(found) = out[from..].find(root) {
            let start = from + found;
            let user = start + root.len();
            // Preceded by a name, it is a folder inside a relative path, not a filesystem root.
            if out[..start].ends_with(|c: char| is_name_char(c) || c == '.') {
                from = user;
                continue;
            }
            let end = out[user..]
                .find(|c: char| !(is_name_char(c) || c == '.'))
                .map_or(out.len(), |i| user + i);
            out.replace_range(start..end, "~");
            from = start + 1;
        }
    }
    // Agent CLIs name per-project folders after the path, e.g. `-Users-name-Sites-app`.
    let mut from = 0;
    while let Some(found) = out[from..].find("-Users-") {
        let user = from + found + "-Users-".len();
        let end = out[user..].find(['-', '/']).map_or(out.len(), |i| user + i);
        out.replace_range(user..end, "user");
        from = user;
    }
    out
}

fn redact_url_credentials(line: &str) -> String {
    let Some(scheme) = line.find("://") else {
        return line.to_string();
    };
    let start = scheme + 3;
    let authority_end = line[start..]
        .find(|c: char| c == '/' || c.is_whitespace())
        .map_or(line.len(), |i| start + i);
    match line[start..authority_end].rfind('@') {
        Some(at) if line[start..start + at].contains(':') => {
            format!("{}{REDACTED}{}", &line[..start], &line[start + at..])
        }
        _ => line.to_string(),
    }
}

fn is_value_delimiter(c: char) -> bool {
    c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '=' | ':' | ',' | ';' | '(' | ')')
}

/// Walks the line word by word, keeping delimiters intact.
fn redact_words(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut secret_follows = false;
    let mut assigned = false;
    let mut rest = line;
    while !rest.is_empty() {
        let word_start = rest
            .find(|c: char| !is_value_delimiter(c))
            .unwrap_or(rest.len());
        let (gap, tail) = rest.split_at(word_start);
        assigned |= gap.contains(['=', ':']);
        out.push_str(gap);
        let word_end = tail.find(is_value_delimiter).unwrap_or(tail.len());
        let (word, after) = tail.split_at(word_end);
        rest = after;
        if word.is_empty() {
            continue;
        }

        let lower = word.to_ascii_lowercase();
        let is_bearer = lower == "bearer";
        let is_token = word.len() >= 16 && TOKEN_PREFIXES.iter().any(|p| word.starts_with(p));
        if !is_bearer && (is_token || (secret_follows && assigned)) {
            out.push_str(REDACTED);
            secret_follows = false;
        } else {
            out.push_str(word);
            // `Bearer <value>` carries no `=`/`:` between the keyword and the credential.
            secret_follows = is_bearer || SECRET_NAMES.iter().any(|n| lower.ends_with(n));
        }
        assigned = is_bearer;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_tokens_assignments_bearer_headers_and_url_credentials() {
        for (input, leaked) in [
            (concat!("key sk-", "ant-abcdefghijklmnop"), "abcdefghijkl"),
            (concat!("ghp", "_abcdefghijklmnopqrstuvwxyz0123"), "ghp_abc"),
            (concat!("AKIA", "ABCDEFGHIJKLMNOP"), "AKIAABC"),
            (
                "jwt eyJhbGciOiJIUzI1.eyJzdWIiOiIxMjM0.SflKxwRJSMeKKF2QT4",
                "SflKx",
            ),
            ("export GITHUB_TOKEN=abc123def", "abc123def"),
            ("\"client_secret\": \"s3cr3tvalue\"", "s3cr3tvalue"),
            ("Authorization: Bearer opaque-value-123", "opaque-value"),
            (
                concat!("postgres", "://admin:pa55word", "@db.local/x"),
                "pa55word",
            ),
        ] {
            let out = redact_sensitive(input);
            assert!(!out.contains(leaked), "{input} -> {out}");
            assert!(out.contains("[REDACTED]"), "{input} -> {out}");
        }
    }

    #[test]
    fn redacts_private_key_blocks_even_when_cut_in_half() {
        let whole = "a\n-----BEGIN RSA PRIVATE KEY-----\nMIIEow\n-----END RSA PRIVATE KEY-----\nb";
        assert_eq!(redact_sensitive(whole), "a\n[REDACTED]\nb");
        let tail_only = "MIIEow\n-----END PRIVATE KEY-----\nb";
        assert_eq!(redact_sensitive(tail_only), "[REDACTED]\nb");
        let head_only = "a\n-----BEGIN PRIVATE KEY-----\nMIIEow";
        assert_eq!(redact_sensitive(head_only), "a\n[REDACTED]");
    }

    #[test]
    fn keeps_repository_folders_that_merely_look_like_home_roots() {
        let status = concat!(" M src/components/ho", "me/Header.tsx");
        assert_eq!(redact_sensitive(status), status);
    }

    #[test]
    fn anonymizes_home_directories_and_leaves_ordinary_text_alone() {
        assert_eq!(
            redact_sensitive(concat!("/Us", "ers/jane/app and /ho", "me/bob")),
            "~/app and ~"
        );
        assert_eq!(
            redact_sensitive("projects/-Users-jane-Sites-app/x"),
            "projects/-Users-user-Sites-app/x"
        );
        let plain = "estimated_tokens: 500\n  let task_id = 3; // ask-me-later";
        assert_eq!(redact_sensitive(plain), plain);
    }
}
