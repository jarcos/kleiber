use crate::application::ports::AgentCommandSpec;
use crate::infrastructure::agents::executor::ProcessExecutor;

fn escape_applescript_string(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(['\r', '\n'], " ")
}

/// Sends a native macOS Notification Center alert with sound when an agent needs user input.
pub fn send_desktop_notification(
    executor: &dyn ProcessExecutor,
    title: &str,
    subtitle: &str,
    body: &str,
) -> Result<(), String> {
    let t = escape_applescript_string(title);
    let s = escape_applescript_string(subtitle);
    let b = escape_applescript_string(body);
    let script = format!(
        "display notification \"{b}\" with title \"{t}\" subtitle \"{s}\" sound name \"Glass\""
    );

    let spec = AgentCommandSpec {
        program: "osascript".into(),
        args: vec!["-e".into(), script],
        env: vec![],
        working_dir: ".".into(),
        command_preview: format!("osascript -e 'display notification \"{t}\"'"),
    };
    let out = executor.execute(&spec)?;
    if out.exit_code != 0 {
        return Err(format!(
            "desktop notification failed ({}): {}",
            out.exit_code,
            out.stderr.trim()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::agents::executor::ProcessOutput;
    use std::sync::Mutex;

    struct RecordingExec {
        exit_code: i32,
        last_script: Mutex<String>,
    }
    impl ProcessExecutor for RecordingExec {
        fn execute(&self, spec: &AgentCommandSpec) -> Result<ProcessOutput, String> {
            *self.last_script.lock().unwrap() = spec.args.get(1).cloned().unwrap_or_default();
            Ok(ProcessOutput {
                exit_code: self.exit_code,
                stdout: String::new(),
                stderr: if self.exit_code == 0 {
                    String::new()
                } else {
                    "osascript error".into()
                },
            })
        }
    }

    #[test]
    fn formats_escaped_applescript_desktop_notification_and_handles_failure() {
        let ok = RecordingExec {
            exit_code: 0,
            last_script: Mutex::new(String::new()),
        };
        send_desktop_notification(&ok, "Kleiber", "Agent \"Claude\"", "Line 1\nLine 2").unwrap();
        let script = ok.last_script.lock().unwrap().clone();
        assert!(script.contains("with title \"Kleiber\""));
        assert!(script.contains("Agent \\\"Claude\\\""));
        assert!(script.contains("Line 1 Line 2"));
        assert!(script.contains("sound name \"Glass\""));

        let err = RecordingExec {
            exit_code: 1,
            last_script: Mutex::new(String::new()),
        };
        assert!(send_desktop_notification(&err, "Kleiber", "Sub", "Body").is_err());
    }
}
