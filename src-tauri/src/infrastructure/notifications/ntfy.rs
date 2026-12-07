use std::sync::Arc;

use crate::application::ports::{AgentCommandSpec, Notifier};
use crate::infrastructure::agents::executor::{ProcessExecutor, SystemProcessExecutor};

/// Optional mobile push notifier powered by `ntfy.sh` (or any self-hosted ntfy server).
pub struct NtfyNotifier {
    server_url: String,
    topic: Option<String>,
    executor: Arc<dyn ProcessExecutor>,
}

impl NtfyNotifier {
    pub fn system(server_url: String, topic: Option<String>) -> Self {
        Self {
            server_url,
            topic,
            executor: Arc::new(SystemProcessExecutor),
        }
    }

    pub fn with_executor(
        server_url: String,
        topic: Option<String>,
        executor: Arc<dyn ProcessExecutor>,
    ) -> Self {
        Self {
            server_url,
            topic,
            executor,
        }
    }
}

impl Notifier for NtfyNotifier {
    fn notify(&self, title: &str, message: &str, priority: &str) -> Result<bool, String> {
        let Some(topic) = self
            .topic
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        else {
            return Ok(false);
        };
        let url = format!("{}/{}", self.server_url.trim_end_matches('/'), topic);
        let spec = AgentCommandSpec {
            program: "curl".to_string(),
            args: vec![
                "-sS".to_string(),
                "-X".to_string(),
                "POST".to_string(),
                "-H".to_string(),
                format!("Title: {title}"),
                "-H".to_string(),
                format!("Priority: {priority}"),
                "-d".to_string(),
                message.to_string(),
                url.clone(),
            ],
            env: vec![],
            working_dir: ".".to_string(),
            command_preview: format!("curl -X POST {url}"),
        };
        let out = self.executor.execute(&spec)?;
        if out.exit_code == 0 {
            Ok(true)
        } else {
            Err(format!(
                "ntfy request failed ({}): {}",
                out.exit_code, out.stderr
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::infrastructure::agents::executor::ProcessOutput;

    struct RecordingExecutor {
        exit_code: i32,
        last_args: Mutex<Vec<String>>,
    }
    impl ProcessExecutor for RecordingExecutor {
        fn execute(&self, spec: &AgentCommandSpec) -> Result<ProcessOutput, String> {
            *self.last_args.lock().unwrap() = spec.args.clone();
            Ok(ProcessOutput {
                exit_code: self.exit_code,
                stdout: "ok".into(),
                stderr: if self.exit_code == 0 {
                    String::new()
                } else {
                    "network error".into()
                },
            })
        }
    }

    #[test]
    fn skips_when_unconfigured_and_posts_when_topic_is_set() {
        let disabled = NtfyNotifier::system("https://ntfy.sh".into(), None);
        assert!(!disabled.notify("Title", "Body", "default").unwrap());

        let ok_exec = Arc::new(RecordingExecutor {
            exit_code: 0,
            last_args: Mutex::new(vec![]),
        });
        let enabled = NtfyNotifier::with_executor(
            "https://ntfy.sh/".into(),
            Some("kleiber-alerts".into()),
            ok_exec.clone(),
        );
        assert!(enabled.notify("Kleiber", "Batch green", "high").unwrap());
        let args = ok_exec.last_args.lock().unwrap();
        assert!(args.iter().any(|a| a == "https://ntfy.sh/kleiber-alerts"));
        assert!(args.iter().any(|a| a == "Priority: high"));

        let fail_exec = Arc::new(RecordingExecutor {
            exit_code: 7,
            last_args: Mutex::new(vec![]),
        });
        let failing = NtfyNotifier::with_executor(
            "https://ntfy.sh".into(),
            Some("kleiber-alerts".into()),
            fail_exec,
        );
        assert!(failing.notify("Kleiber", "Fail", "high").is_err());
    }
}
