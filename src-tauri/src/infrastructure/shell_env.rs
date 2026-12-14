//! Restores the environment apps launched from Finder or the Dock are missing: they only
//! inherit the minimal system `PATH`, so agent CLIs cannot be found, and no locale, so tools
//! such as `pbcopy` read UTF-8 text as Mac Roman.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

const MARKER: &str = "__KLEIBER_PATH__";
const SYSTEM_LOCATIONS: [&str; 2] = ["/opt/homebrew/bin", "/usr/local/bin"];
const HOME_LOCATIONS: [&str; 2] = [".local/bin", ".cargo/bin"];

/// `LC_CTYPE` applied when no UTF-8 character locale is in effect.
pub const FALLBACK_CTYPE: &str = "en_US.UTF-8";

/// POSIX `sh` script applying the same rule inside a pane before running its arguments: a
/// running tmux server hands panes its own environment, which only the pane can inspect.
pub const UTF8_PANE_GUARD: &str = "case \"${LC_ALL:-${LC_CTYPE:-$LANG}}\" in \
    *[Uu][Tt][Ff]-8*|*[Uu][Tt][Ff]8*) ;; \
    *) unset LC_ALL; export LC_CTYPE=en_US.UTF-8 ;; \
    esac; exec env \"$@\"";

/// Whether the character locale in effect (POSIX precedence, empty means unset) is not UTF-8.
/// Callers then drop `LC_ALL`, which would win over the `LC_CTYPE` they set.
pub fn needs_utf8_ctype(lc_all: Option<&str>, lc_ctype: Option<&str>, lang: Option<&str>) -> bool {
    let effective = [lc_all, lc_ctype, lang]
        .into_iter()
        .flatten()
        .find(|value| !value.is_empty())
        .unwrap_or_default()
        .to_ascii_lowercase();
    !(effective.contains("utf-8") || effective.contains("utf8"))
}

/// Applies [`needs_utf8_ctype`] to this process's environment.
pub fn process_needs_utf8_ctype() -> bool {
    let var = |name| std::env::var(name).ok();
    needs_utf8_ctype(
        var("LC_ALL").as_deref(),
        var("LC_CTYPE").as_deref(),
        var("LANG").as_deref(),
    )
}

/// Extracts the `PATH` printed between markers, ignoring shell startup noise.
pub fn parse_marked_path(stdout: &str) -> Option<String> {
    let (_, rest) = stdout.split_once(MARKER)?;
    let (path, _) = rest.split_once(MARKER)?;
    (!path.is_empty()).then(|| path.to_string())
}

/// Merges the login-shell `PATH`, the inherited one, and common install locations.
pub fn merge_search_path(login: Option<&str>, current: &str, home: Option<&Path>) -> String {
    let inherited = login.into_iter().chain([current]);
    let home_locations = home.into_iter().flat_map(|dir| {
        HOME_LOCATIONS
            .iter()
            .map(move |location| dir.join(location).to_string_lossy().into_owned())
    });
    let candidates = inherited
        .flat_map(|path| path.split(':').map(str::to_string))
        .chain(SYSTEM_LOCATIONS.iter().map(|location| location.to_string()))
        .chain(home_locations);

    let mut entries: Vec<String> = Vec::new();
    for entry in candidates {
        // Relative entries would resolve against whichever project directory is active.
        if entry.starts_with('/') && !entries.contains(&entry) {
            entries.push(entry);
        }
    }
    entries.join(":")
}

/// Asks the user's shell for its `PATH`, giving up after `timeout`.
pub fn read_login_path(shell: &str, timeout: Duration) -> Option<String> {
    // Interactive + login so both profile and rc files contribute their entries.
    let script = format!("printf '{MARKER}%s{MARKER}' \"$PATH\"");
    let mut child = Command::new(shell)
        .args(["-ilc", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut output = String::new();
        let _ = stdout.read_to_string(&mut output);
        let _ = sender.send(output);
    });
    let output = receiver.recv_timeout(timeout).ok();
    let _ = child.kill();
    let _ = child.wait();
    parse_marked_path(&output?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    fn fake_shell(name: &str, body: &str) -> PathBuf {
        let file = std::env::temp_dir().join(format!("kleiber-{name}-{}", std::process::id()));
        fs::write(&file, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        file
    }

    #[test]
    fn requires_a_fallback_only_without_an_effective_utf8_locale() {
        assert!(needs_utf8_ctype(None, None, None));
        assert!(needs_utf8_ctype(Some(""), Some(""), Some("")));
        assert!(needs_utf8_ctype(None, None, Some("C")));
        // `LC_ALL` wins over a UTF-8 `LANG`, and `LC_CTYPE` does too.
        assert!(needs_utf8_ctype(Some("C"), None, Some("es_ES.UTF-8")));
        assert!(needs_utf8_ctype(None, Some("POSIX"), Some("es_ES.UTF-8")));

        assert!(!needs_utf8_ctype(None, None, Some("es_ES.UTF-8")));
        assert!(!needs_utf8_ctype(Some(""), Some("UTF-8"), None));
        assert!(!needs_utf8_ctype(Some("ja_JP.utf8"), Some("C"), None));
        assert!(UTF8_PANE_GUARD.contains(&format!("LC_CTYPE={FALLBACK_CTYPE} ")));
    }

    #[test]
    fn parses_path_between_markers_ignoring_startup_noise() {
        let out = format!("welcome!\n{MARKER}/opt/tools/bin:/usr/bin{MARKER}\nbye");
        assert_eq!(
            parse_marked_path(&out).as_deref(),
            Some("/opt/tools/bin:/usr/bin")
        );
        assert_eq!(parse_marked_path("no markers"), None);
        assert_eq!(parse_marked_path(&format!("{MARKER}{MARKER}")), None);
        assert_eq!(parse_marked_path(&format!("{MARKER}/usr/bin")), None);
    }

    #[test]
    fn merges_login_first_then_current_then_common_locations_without_duplicates() {
        let merged = merge_search_path(
            Some("/custom/bin:/usr/bin"),
            "/usr/bin:/bin::relative",
            Some(Path::new("/tmp/someone")),
        );
        assert_eq!(
            merged,
            "/custom/bin:/usr/bin:/bin:/opt/homebrew/bin:/usr/local/bin:\
             /tmp/someone/.local/bin:/tmp/someone/.cargo/bin"
        );
    }

    #[test]
    fn falls_back_to_common_locations_when_shell_and_home_are_unavailable() {
        assert_eq!(
            merge_search_path(None, "/usr/bin", None),
            "/usr/bin:/opt/homebrew/bin:/usr/local/bin"
        );
    }

    #[test]
    fn reads_path_from_the_users_shell() {
        let shell = fake_shell(
            "ok-shell",
            &format!("echo noise\nprintf '{MARKER}%s{MARKER}' /from/shell/bin"),
        );
        let path = read_login_path(shell.to_str().unwrap(), Duration::from_secs(5));
        assert_eq!(path.as_deref(), Some("/from/shell/bin"));
        let _ = fs::remove_file(shell);
    }

    #[test]
    fn gives_up_on_a_hanging_or_missing_shell() {
        let shell = fake_shell("slow-shell", "exec sleep 5");
        let started = std::time::Instant::now();
        assert_eq!(
            read_login_path(shell.to_str().unwrap(), Duration::from_millis(200)),
            None
        );
        assert!(started.elapsed() < Duration::from_secs(3));
        assert_eq!(
            read_login_path("/nonexistent/shell", Duration::from_secs(1)),
            None
        );
        let _ = fs::remove_file(shell);
    }
}
