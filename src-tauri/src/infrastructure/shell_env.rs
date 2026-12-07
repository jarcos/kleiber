//! Restores the user's command search path for apps launched from Finder or the Dock,
//! which only inherit the minimal system `PATH` and therefore cannot find agent CLIs.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

const MARKER: &str = "__KLEIBER_PATH__";
const SYSTEM_LOCATIONS: [&str; 2] = ["/opt/homebrew/bin", "/usr/local/bin"];
const HOME_LOCATIONS: [&str; 2] = [".local/bin", ".cargo/bin"];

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
