use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use crate::application::ports::{AgentCommandSpec, AgentRunner, SessionOutcome, SessionRequest};
use crate::domain::permission::TerminalPermissionMode;
use crate::domain::routing::{ModelEffort, ProviderKind};
use crate::domain::session::{ExecutionMode, SessionStatus};
use crate::infrastructure::agents::executor::{
    format_command_preview, ProcessExecutor, SystemProcessExecutor,
};
use crate::infrastructure::agents::process_registry::SESSION_ID_ENV;
use crate::infrastructure::agents::tmux::wrap_in_tmux_command;
use crate::infrastructure::config::expand_user_path;

/// Reference adapter for Claude Code CLI with isolated `CLAUDE_CONFIG_DIR`
/// and strict zero-bloat `--strict-mcp-config`.
pub struct ClaudeCliAdapter {
    executor: Arc<dyn ProcessExecutor>,
    temp_dir: PathBuf,
}

impl ClaudeCliAdapter {
    pub fn new(temp_dir: PathBuf) -> Self {
        Self::with_executor(Arc::new(SystemProcessExecutor), temp_dir)
    }

    pub fn with_executor(executor: Arc<dyn ProcessExecutor>, temp_dir: PathBuf) -> Self {
        Self { executor, temp_dir }
    }

    fn effort_flag(effort: ModelEffort) -> &'static str {
        match effort {
            ModelEffort::Low => "low",
            ModelEffort::Medium => "medium",
            ModelEffort::High => "high",
        }
    }

    fn permission_flags(mode: TerminalPermissionMode) -> &'static [&'static str] {
        match mode {
            TerminalPermissionMode::Ask => &[],
            TerminalPermissionMode::Auto => &["--permission-mode", "auto"],
            TerminalPermissionMode::Skip => &["--dangerously-skip-permissions"],
        }
    }

    fn write_ephemeral_mcp_config(&self, session_id: &str) -> Result<PathBuf, String> {
        fs::create_dir_all(&self.temp_dir)
            .map_err(|e| format!("failed to prepare ephemeral mcp dir: {e}"))?;
        let path = self.temp_dir.join(format!("mcp-{session_id}.json"));
        // Minimal empty config guarantees zero global MCP bloat when no MCP is requested.
        fs::write(&path, r#"{"mcpServers":{}}"#)
            .map_err(|e| format!("failed to write ephemeral mcp config: {e}"))?;
        Ok(path)
    }
}

impl AgentRunner for ClaudeCliAdapter {
    fn provider_kind(&self) -> ProviderKind {
        ProviderKind::ClaudeCli
    }

    fn build_command(&self, request: &SessionRequest) -> Result<AgentCommandSpec, String> {
        let program = request
            .provider_binary
            .clone()
            .unwrap_or_else(|| "claude".to_string());

        let mut env = Vec::new();
        if let Some(cfg_dir) = &request.provider_config_dir {
            env.push((
                "CLAUDE_CONFIG_DIR".to_string(),
                expand_user_path(cfg_dir).display().to_string(),
            ));
        }

        let mut args = vec![
            "--model".to_string(),
            request.recommendation.model.clone(),
            "--effort".to_string(),
            Self::effort_flag(request.recommendation.effort).to_string(),
        ];

        // Unattended runs keep their own permission behaviour.
        if request.mode == ExecutionMode::Conductor {
            args.extend(
                Self::permission_flags(request.permission_mode)
                    .iter()
                    .map(|flag| flag.to_string()),
            );
        }

        // Zero-bloat MCP enforcement when 0 MCPs are required for the task
        if request.allowed_mcps.is_empty() {
            let mcp_path = self.write_ephemeral_mcp_config(&request.session_id)?;
            args.push("--strict-mcp-config".to_string());
            args.push("--mcp-config".to_string());
            args.push(mcp_path.display().to_string());
        }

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
                args.push("-p".to_string());
                args.push(prompt);
                args.push("--output-format".to_string());
                args.push("stream-json".to_string());
                args.push("--verbose".to_string());
            }
            ExecutionMode::Conductor => {
                if request.resume {
                    args.push("--continue".to_string());
                    if let Some(note) = request
                        .resume_message
                        .as_deref()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        args.push("--".to_string());
                        args.push(note.to_string());
                    }
                } else {
                    // Terminate variadic `--mcp-config <configs...>` so Claude treats the
                    // brief as the interactive prompt rather than another MCP config path.
                    args.push("--".to_string());
                    args.push(request.context_pack_md.clone());
                }
            }
        }

        let command_preview = format_command_preview(&env, &program, &args);
        env.push((SESSION_ID_ENV.to_string(), request.session_id.clone()));
        Ok(AgentCommandSpec {
            program,
            args,
            env,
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
    use crate::domain::routing::ModelRecommendation;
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
            session_id: "test-claude".into(),
            working_dir: "~/Projects/demo".into(),
            mode,
            recommendation: ModelRecommendation {
                provider_id: "claude-personal".into(),
                provider_name: "Claude Code".into(),
                provider_kind: ProviderKind::ClaudeCli,
                model: "opus".into(),
                effort: ModelEffort::High,
                reason: "Deep task".into(),
            },
            context_pack_md: "# Brief".into(),
            allowed_mcps: vec![],
            rtk_enabled: true,
            provider_binary: None,
            provider_config_dir: Some("~/.claude-personal".into()),
            resume: false,
            resume_message: None,
            permission_mode: Default::default(),
        }
    }

    #[test]
    fn builds_strict_zero_bloat_claude_command_and_launches_both_modes() {
        let dir = std::env::temp_dir().join(format!(
            "kleiber-claude-adapter-test-{}",
            std::process::id()
        ));
        let adapter = ClaudeCliAdapter::with_executor(
            Arc::new(StubExec {
                exit_code: 0,
                stdout: "{\"type\":\"result\",\"text\":\"done\"}\n".into(),
                stderr: String::new(),
            }),
            dir.clone(),
        );
        assert_eq!(adapter.provider_kind(), ProviderKind::ClaudeCli);

        let orch_req = sample_request(ExecutionMode::Orchestrator);
        let spec = adapter.build_command(&orch_req).unwrap();
        assert_eq!(spec.program, "claude");
        assert!(spec.args.contains(&"--strict-mcp-config".to_string()));
        assert!(spec.args.contains(&"stream-json".to_string()));
        assert_eq!(spec.env[0].0, "CLAUDE_CONFIG_DIR");

        let orch_out = adapter.launch_session(&orch_req).unwrap();
        assert_eq!(orch_out.status, SessionStatus::Completed);
        assert_eq!(orch_out.exit_code, Some(0));

        let cond_req = sample_request(ExecutionMode::Conductor);
        let cond_spec = adapter.build_command(&cond_req).unwrap();
        let mcp_idx = cond_spec
            .args
            .iter()
            .position(|a| a == "--mcp-config")
            .unwrap();
        let sep_idx = cond_spec.args.iter().position(|a| a == "--").unwrap();
        assert!(sep_idx > mcp_idx);
        assert_eq!(cond_spec.args[sep_idx + 1], "# Brief");

        let cond_out = adapter.launch_session(&cond_req).unwrap();
        assert_eq!(cond_out.status, SessionStatus::Running);
        assert!(cond_out.tmux_session.is_some());

        let failing = ClaudeCliAdapter::with_executor(
            Arc::new(StubExec {
                exit_code: 1,
                stdout: String::new(),
                stderr: "tmux error".into(),
            }),
            dir.clone(),
        );
        assert_eq!(
            failing.launch_session(&cond_req).unwrap().status,
            SessionStatus::Failed
        );
        assert_eq!(
            failing.launch_session(&orch_req).unwrap().status,
            SessionStatus::Failed
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn builds_continue_command_when_resuming_claude_sessions() {
        let dir =
            std::env::temp_dir().join(format!("kleiber-claude-resume-test-{}", std::process::id()));
        let adapter = ClaudeCliAdapter::new(dir.clone());

        let mut cond_resume = sample_request(ExecutionMode::Conductor);
        cond_resume.resume = true;
        let spec = adapter.build_command(&cond_resume).unwrap();
        assert!(spec.args.contains(&"--continue".to_string()));
        assert!(!spec.args.contains(&"# Brief".to_string()));
        assert!(!spec.args.contains(&"--".to_string()));

        cond_resume.resume_message = Some("Continue from prod check".into());
        let with_note = adapter.build_command(&cond_resume).unwrap();
        assert!(with_note.args.contains(&"--continue".to_string()));
        let sep = with_note.args.iter().position(|a| a == "--").unwrap();
        assert_eq!(with_note.args[sep + 1], "Continue from prod check");

        let mut orch_resume = sample_request(ExecutionMode::Orchestrator);
        orch_resume.resume = true;
        let orch_spec = adapter.build_command(&orch_resume).unwrap();
        assert!(orch_spec.args.contains(&"--continue".to_string()));
        assert!(orch_spec
            .args
            .contains(&"Continue the previous session and complete the task.".to_string()));

        let _ = fs::remove_dir_all(&dir);
    }
    #[test]
    fn tags_the_agent_process_with_its_session_id_without_cluttering_the_preview() {
        let adapter = ClaudeCliAdapter::new(std::env::temp_dir().join("kleiber-claude-env-test"));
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
        let adapter = ClaudeCliAdapter::new(std::env::temp_dir().join("kleiber-claude-perm-test"));
        let args = |mode, permission, resume| {
            let mut request = sample_request(mode);
            request.permission_mode = permission;
            request.resume = resume;
            adapter.build_command(&request).unwrap().args
        };
        let flags: [(TerminalPermissionMode, &[&str]); 2] = [
            (Auto, &["--permission-mode", "auto"]),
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
