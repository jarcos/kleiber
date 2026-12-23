use std::collections::HashSet;
use std::fs;
use std::path::Path;

use crate::domain::mcp::McpServerSpec;
use crate::infrastructure::config::expand_user_path;

/// POSIX `sh` wrapper that loads `KEY=VALUE` lines from `$1` without shell-evaluating values
/// and then `exec`s the MCP stdio command (`$@`). Keeping the env-file path here ensures secret
/// values never enter generated temp JSON configs, Kleiber logs, or command previews.
const ENV_FILE_EXEC_SH: &str = r#"set -e
env_file="$1"; shift
cr=$(printf '\r')
while IFS= read -r line || [ -n "$line" ]; do
  line="${line%$cr}"
  trimmed="${line#"${line%%[![:space:]]*}"}"
  case "$trimmed" in ""|'#'*) continue ;; esac
  case "$trimmed" in export[[:space:]]*) trimmed="${trimmed#export}" ;; esac
  case "$trimmed" in
    *=*)
      key="${trimmed%%=*}"
      key="${key#"${key%%[![:space:]]*}"}"
      key="${key%"${key##*[![:space:]]*}"}"
      case "$key" in ""|[0-9]*|*[!A-Za-z0-9_]*) continue ;; esac
      val="${trimmed#*=}"
      val="${val#"${val%%[![:space:]]*}"}"
      val="${val%"${val##*[![:space:]]*}"}"
      case "$val" in
        '"'*'"') val="${val#\"}"; val="${val%\"}" ;;
        "'"*"'") val="${val#\'}"; val="${val%\'}" ;;
      esac
      export "$key=$val"
      ;;
  esac
done < "$env_file"
exec "$@""#;

/// Command and arguments that start a catalog server over stdio, loading its env file if any.
/// `None` for metadata-only entries.
pub fn stdio_command(server: &McpServerSpec) -> Option<(String, Vec<String>)> {
    let raw_command = server
        .command
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())?;
    let command = expand_user_path(raw_command).display().to_string();
    let args = server
        .args
        .iter()
        .map(|arg| expand_user_path(arg).display().to_string());

    let Some(env_file) = server
        .env_file
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return Some((command, args.collect()));
    };
    let mut wrapped = vec![
        "-c".to_string(),
        ENV_FILE_EXEC_SH.to_string(),
        "kleiber-mcp-env".to_string(),
        expand_user_path(env_file).display().to_string(),
        command,
    ];
    wrapped.extend(args);
    Some(("/bin/sh".to_string(), wrapped))
}

/// File holding the strict MCP config of one session.
pub fn ephemeral_mcp_file_name(session_id: &str) -> String {
    format!("mcp-{session_id}.json")
}

/// Deletes the generated MCP configs of sessions that are no longer live; returns how many.
/// Files Kleiber did not generate are left alone.
pub fn prune_ephemeral_mcp_configs(dir: &Path, live_session_ids: &HashSet<String>) -> usize {
    let live: HashSet<String> = live_session_ids
        .iter()
        .map(|id| ephemeral_mcp_file_name(id))
        .collect();
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name.starts_with("mcp-")
                && name.ends_with(".json")
                && !live.contains(&name)
                && entry.file_type().is_ok_and(|t| t.is_file())
                && fs::remove_file(entry.path()).is_ok()
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prunes_only_generated_configs_of_finished_sessions() {
        let dir = std::env::temp_dir().join(format!("kleiber-mcp-prune-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(prune_ephemeral_mcp_configs(&dir, &HashSet::new()), 0);
        fs::create_dir_all(&dir).unwrap();
        for name in [
            "mcp-live.json",
            "mcp-old.json",
            "mcp-preview-t1.json",
            "notes.json",
        ] {
            fs::write(dir.join(name), "{}").unwrap();
        }
        let live = HashSet::from(["live".to_string()]);
        assert_eq!(prune_ephemeral_mcp_configs(&dir, &live), 2);
        assert!(dir.join("mcp-live.json").exists());
        assert!(dir.join("notes.json").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
