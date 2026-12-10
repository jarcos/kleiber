use std::collections::HashMap;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use crate::application::ports::{AgentCommandSpec, SessionTerminator};
use crate::infrastructure::agents::executor::{ProcessExecutor, ProcessOutput};
use crate::infrastructure::config::expand_user_path;

/// Environment variable carrying the Kleiber session id into every agent process.
pub const SESSION_ID_ENV: &str = "KLEIBER_SESSION_ID";

/// Tracks the process group of every running agent session so it can be terminated.
#[derive(Default)]
pub struct ProcessRegistry {
    pids: Mutex<HashMap<String, u32>>,
}

impl ProcessRegistry {
    pub fn pid_of(&self, session_id: &str) -> Option<u32> {
        self.pids.lock().ok()?.get(session_id).copied()
    }

    fn register(&self, session_id: &str, pid: u32) {
        if let Ok(mut pids) = self.pids.lock() {
            pids.insert(session_id.to_string(), pid);
        }
    }

    fn unregister(&self, session_id: &str) {
        if let Ok(mut pids) = self.pids.lock() {
            pids.remove(session_id);
        }
    }
}

impl SessionTerminator for ProcessRegistry {
    fn terminate(&self, session_id: &str) -> Result<bool, String> {
        let Some(pid) = self.pid_of(session_id) else {
            return Ok(false);
        };
        // Each agent runs in its own process group: signal the whole group (agent + children).
        let status = Command::new("kill")
            .args(["-TERM", &format!("-{pid}")])
            .status()
            .map_err(|e| format!("failed to signal session '{session_id}': {e}"))?;
        Ok(status.success())
    }
}

/// Process executor that runs each command in its own process group and registers it under
/// its `KLEIBER_SESSION_ID`, so the God Mode kill switch can terminate it.
pub struct TrackedProcessExecutor {
    registry: Arc<ProcessRegistry>,
}

impl TrackedProcessExecutor {
    pub fn new(registry: Arc<ProcessRegistry>) -> Self {
        Self { registry }
    }
}

impl ProcessExecutor for TrackedProcessExecutor {
    fn execute(&self, spec: &AgentCommandSpec) -> Result<ProcessOutput, String> {
        let mut cmd = Command::new(&spec.program);
        cmd.args(&spec.args)
            .current_dir(expand_user_path(&spec.working_dir))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0);
        for (key, value) in &spec.env {
            cmd.env(key, value);
        }
        let child = cmd
            .spawn()
            .map_err(|e| format!("failed to run '{}': {e}", spec.program))?;

        let session_id = spec
            .env
            .iter()
            .find(|(k, _)| k == SESSION_ID_ENV)
            .map(|(_, v)| v.clone());
        if let Some(id) = &session_id {
            self.registry.register(id, child.id());
        }
        let output = child.wait_with_output();
        if let Some(id) = &session_id {
            self.registry.unregister(id);
        }
        let output = output.map_err(|e| format!("failed to wait for '{}': {e}", spec.program))?;
        Ok(ProcessOutput {
            exit_code: output.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&output.stdout).to_string(),
            stderr: String::from_utf8_lossy(&output.stderr).to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::thread;
    use std::time::{Duration, Instant};

    use super::*;

    fn spec(script: &str, session: Option<&str>) -> AgentCommandSpec {
        AgentCommandSpec {
            program: "sh".into(),
            args: vec!["-c".into(), script.into()],
            env: session
                .map(|s| vec![(SESSION_ID_ENV.to_string(), s.to_string())])
                .unwrap_or_default(),
            working_dir: std::env::temp_dir().display().to_string(),
            command_preview: "sh".into(),
        }
    }

    #[test]
    fn runs_commands_and_captures_output() {
        let registry = Arc::new(ProcessRegistry::default());
        let exec = TrackedProcessExecutor::new(registry.clone());
        let out = exec
            .execute(&spec("echo hi; echo oops >&2; exit 3", Some("s-ok")))
            .unwrap();
        assert_eq!(out.exit_code, 3);
        assert_eq!(out.stdout.trim(), "hi");
        assert_eq!(out.stderr.trim(), "oops");
        assert_eq!(registry.pid_of("s-ok"), None, "unregistered after exit");
        assert!(exec
            .execute(&AgentCommandSpec {
                program: "kleiber-definitely-missing-binary".into(),
                ..spec("", None)
            })
            .is_err());
    }

    #[test]
    fn terminates_a_running_session_process_group() {
        let registry = Arc::new(ProcessRegistry::default());
        assert!(!registry.terminate("unknown").unwrap());

        let exec = TrackedProcessExecutor::new(registry.clone());
        let worker = thread::spawn(move || exec.execute(&spec("sleep 30 & wait", Some("s-long"))));

        let deadline = Instant::now() + Duration::from_secs(5);
        while registry.pid_of("s-long").is_none() {
            assert!(Instant::now() < deadline, "process never registered");
            thread::sleep(Duration::from_millis(20));
        }
        let started = Instant::now();
        assert!(registry.terminate("s-long").unwrap());
        let out = worker.join().unwrap().unwrap();
        assert_ne!(out.exit_code, 0);
        assert!(started.elapsed() < Duration::from_secs(10));
    }
}
