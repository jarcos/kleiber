use std::sync::Arc;

use crate::application::ports::{AgentCommandSpec, AgentRunner, SessionOutcome, SessionRequest};
use crate::domain::permission::TerminalPermissionMode;
use crate::domain::routing::ProviderKind;
use crate::domain::session::{ExecutionMode, SessionStatus};
use crate::infrastructure::agents::executor::{
    format_command_preview, ProcessExecutor, SystemProcessExecutor,
};
use crate::infrastructure::agents::process_registry::SESSION_ID_ENV;
use crate::infrastructure::agents::tmux::wrap_in_tmux_command;

/// Reference adapter for Google Antigravity CLI (`agy`).
pub struct AgyCliAdapter {
    executor: Arc<dyn ProcessExecutor>,
}

impl AgyCliAdapter {
    pub fn new() -> Self {
        Self::with_executor(Arc::new(SystemProcessExecutor))
    }

    pub fn with_executor(executor: Arc<dyn ProcessExecutor>) -> Self {
        Self { executor }
    }

    fn permission_flags(mode: TerminalPermissionMode) -> &'static [&'static str] {
        match mode {
            TerminalPermissionMode::Ask => &[],
            TerminalPermissionMode::Auto => &["--mode", "auto"],
            TerminalPermissionMode::Skip => &["--dangerously-skip-permissions"],
        }
    }
}

impl Default for AgyCliAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentRunner for AgyCliAdapter {
    fn provider_kind(&self) -> ProviderKind {
        ProviderKind::AgyCli
    }

    fn build_command(&self, request: &SessionRequest) -> Result<AgentCommandSpec, String> {
        let program = request
            .provider_binary
            .clone()
            .unwrap_or_else(|| "agy".to_string());

        let mut args = vec!["--model".to_string(), request.recommendation.model.clone()];

        match request.mode {
            ExecutionMode::Orchestrator => {
                if request.resume {
                    args.push("--continue".to_string());
                }
                let prompt = if request.resume {
                    request
                        .resume_message
                        .as_deref()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or("Continue the previous session and complete the task.")
                        .to_string()
                } else {
                    request.context_pack_md.clone()
                };
                args.push("--mode".to_string());
                args.push("auto".to_string());
                args.push("--output-format".to_string());
                args.push("stream-json".to_string());
                args.push("-p".to_string());
                args.push(prompt);
            }
            ExecutionMode::Conductor => {
                args.extend(
                    Self::permission_flags(request.permission_mode)
                        .iter()
                        .map(|flag| flag.to_string()),
                );
                if request.resume {
                    args.push("--continue".to_string());
                    if let Some(note) = request
                        .resume_message
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        args.push("-i".to_string());
                        args.push(note.to_string());
                    }
                } else {
                    args.push("-i".to_string());
                    args.push(request.context_pack_md.clone());
                }
            }
        }

        let command_preview = format_command_preview(&[], &program, &args);
        Ok(AgentCommandSpec {
            program,
            args,
            env: vec![(SESSION_ID_ENV.to_string(), request.session_id.clone())],
            working_dir: request.working_dir.clone(),
            command_preview,
        })
    }

    fn launch_session(&self, request: &SessionRequest) -> Result<SessionOutcome, String> {
        let base_spec = self.build_command(request)?;
        match request.mode {
            ExecutionMode::Conductor => {
                let (tmux_name, wrapped) = wrap_in_tmux_command(&request.session_id, &base_spec);
                let out = self.executor.execute(&wrapped)?;
                if out.exit_code == 0 {
                    Ok(SessionOutcome {
                        status: SessionStatus::Running,
                        exit_code: None,
                        tmux_session: Some(tmux_name.clone()),
                        output_summary: format!("Conductor session active in tmux '{tmux_name}'."),
                        raw_lines: vec![format!("Started tmux session {tmux_name}")],
                    })
                } else {
                    Ok(SessionOutcome {
                        status: SessionStatus::Failed,
                        exit_code: Some(out.exit_code),
                        tmux_session: None,
                        output_summary: out.stderr.trim().to_string(),
                        raw_lines: vec![out.stderr],
                    })
                }
            }
            ExecutionMode::Orchestrator => {
                let out = self.executor.execute(&base_spec)?;
                let mut raw_lines: Vec<String> = out
                    .stdout
                    .lines()
                    .chain(out.stderr.lines())
                    .map(|l| l.to_string())
                    .filter(|l| !l.trim().is_empty())
                    .collect();
                if raw_lines.is_empty() {
                    raw_lines.push("(no output)".to_string());
                }
                let summary = raw_lines.last().cloned().unwrap_or_default();
                let status = if out.exit_code == 0 {
                    SessionStatus::Completed
                } else {
                    SessionStatus::Failed
                };
                Ok(SessionOutcome {
                    status,
                    exit_code: Some(out.exit_code),
                    tmux_session: None,
                    output_summary: summary,
                    raw_lines,
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::permission::TerminalPermissionMode;
    use crate::domain::routing::{ModelEffort, ModelRecommendation};
    use crate::infrastructure::agents::executor::ProcessOutput;

    struct StubExec {
        exit_code: i32,
        stdout: String,
        stderr: String,
    }
    impl ProcessExecutor for StubExec {
        fn execute(&self, _: &AgentCommandSpec) -> Result<ProcessOutput, String> {
            Ok(ProcessOutput {
                exit_code: self.exit_code,
                stdout: self.stdout.clone(),
                stderr: self.stderr.clone(),
            })
        }
    }

    fn sample_request(mode: ExecutionMode) -> SessionRequest {
        SessionRequest {
            session_id: "test-agy".into(),
            working_dir: "~/Projects/demo".into(),
            mode,
            recommendation: ModelRecommendation {
                provider_id: "antigravity".into(),
                provider_name: "Antigravity (Google AI Pro)".into(),
                provider_kind: ProviderKind::AgyCli,
                model: "gemini-4-neon-high".into(),
                effort: ModelEffort::High,
                reason: "Deep task".into(),
            },
            context_pack_md: "# Brief".into(),
            allowed_mcps: vec![],
            rtk_enabled: true,
            provider_binary: None,
            provider_config_dir: None,
            resume: false,
            resume_message: None,
            permission_mode: Default::default(),
        }
    }

    #[test]
    fn builds_agy_commands_and_handles_conductor_and_orchestrator_modes() {
        let adapter = AgyCliAdapter::with_executor(Arc::new(StubExec {
            exit_code: 0,
            stdout: "{\"event\":\"done\"}\n".into(),
            stderr: String::new(),
        }));
        assert_eq!(adapter.provider_kind(), ProviderKind::AgyCli);

        let orch = sample_request(ExecutionMode::Orchestrator);
        let spec = adapter.build_command(&orch).unwrap();
        assert_eq!(spec.program, "agy");
        assert!(spec.args.contains(&"gemini-4-neon-high".to_string()));
        assert!(spec.args.contains(&"stream-json".to_string()));
        assert_eq!(
            adapter.launch_session(&orch).unwrap().status,
            SessionStatus::Completed
        );

        let cond = sample_request(ExecutionMode::Conductor);
        let cond_spec = adapter.build_command(&cond).unwrap();
        assert!(cond_spec.args.contains(&"-i".to_string()));
        assert_eq!(
            adapter.launch_session(&cond).unwrap().status,
            SessionStatus::Running
        );

        let failing = AgyCliAdapter::with_executor(Arc::new(StubExec {
            exit_code: 1,
            stdout: String::new(),
            stderr: "boom".into(),
        }));
        assert_eq!(
            failing.launch_session(&cond).unwrap().status,
            SessionStatus::Failed
        );
        assert_eq!(
            failing.launch_session(&orch).unwrap().status,
            SessionStatus::Failed
        );
    }

    #[test]
    fn builds_continue_command_when_resuming_agy_sessions() {
        let adapter = AgyCliAdapter::new();

        let mut cond_resume = sample_request(ExecutionMode::Conductor);
        cond_resume.resume = true;
        let spec = adapter.build_command(&cond_resume).unwrap();
        assert!(spec.args.contains(&"--continue".to_string()));
        assert!(!spec.args.contains(&"-i".to_string()));
        assert!(!spec.args.contains(&"# Brief".to_string()));

        cond_resume.resume_message = Some("Pick up API split".into());
        let with_note = adapter.build_command(&cond_resume).unwrap();
        assert!(with_note.args.contains(&"--continue".to_string()));
        let i_idx = with_note.args.iter().position(|a| a == "-i").unwrap();
        assert_eq!(with_note.args[i_idx + 1], "Pick up API split");

        let mut orch_resume = sample_request(ExecutionMode::Orchestrator);
        orch_resume.resume = true;
        let orch_spec = adapter.build_command(&orch_resume).unwrap();
        assert!(orch_spec.args.contains(&"--continue".to_string()));
        assert!(orch_spec
            .args
            .contains(&"Continue the previous session and complete the task.".to_string()));
    }
    #[test]
    fn tags_the_agent_process_with_its_session_id_without_cluttering_the_preview() {
        let adapter = AgyCliAdapter::new();
        let spec = adapter
            .build_command(&sample_request(ExecutionMode::Orchestrator))
            .unwrap();
        let tagged = spec
            .env
            .iter()
            .find(|(k, _)| k == crate::infrastructure::agents::process_registry::SESSION_ID_ENV)
            .map(|(_, v)| v.clone());
        assert_eq!(
            tagged.as_deref(),
            Some(
                sample_request(ExecutionMode::Orchestrator)
                    .session_id
                    .as_str()
            )
        );
        assert!(!spec.command_preview.contains("KLEIBER_SESSION_ID"));
    }

    #[test]
    fn maps_the_permission_mode_to_interactive_flags_only() {
        use TerminalPermissionMode::{Ask, Auto, Skip};
        let adapter = AgyCliAdapter::new();
        let args = |mode, permission, resume| {
            let mut request = sample_request(mode);
            request.permission_mode = permission;
            request.resume = resume;
            adapter.build_command(&request).unwrap().args
        };
        let flags: [(TerminalPermissionMode, &[&str]); 2] = [
            (Auto, &["--mode", "auto"]),
            (Skip, &["--dangerously-skip-permissions"]),
        ];
        for resume in [false, true] {
            let plain = args(ExecutionMode::Conductor, Ask, resume);
            for (permission, expected) in flags {
                let mut with_flags = args(ExecutionMode::Conductor, permission, resume);
                let at = with_flags
                    .windows(expected.len())
                    .position(|w| w == expected)
                    .unwrap();
                // Anything after the prompt separator would be read as prompt text.
                let prompt = with_flags.iter().position(|a| a == "--" || a == "-i");
                assert!(prompt.map_or(true, |p| at < p));
                with_flags.drain(at..at + expected.len());
                assert_eq!(with_flags, plain);
            }
        }
        let unattended = args(ExecutionMode::Orchestrator, Ask, false);
        for permission in [Auto, Skip] {
            assert_eq!(
                args(ExecutionMode::Orchestrator, permission, false),
                unattended
            );
        }
    }
}
