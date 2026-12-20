use crate::application::ports::{AgentCommandSpec, SessionOutcome, SessionRequest};
use crate::domain::session::{ExecutionMode, SessionStatus};
use crate::infrastructure::agents::executor::ProcessExecutor;
use crate::infrastructure::agents::tmux::wrap_in_tmux_command;

/// Runs an adapter's command: Conductor launches inside a detached `tmux` session,
/// Orchestrator runs to completion and reports the collected output.
pub fn launch_spec(
    executor: &dyn ProcessExecutor,
    request: &SessionRequest,
    base_spec: &AgentCommandSpec,
) -> Result<SessionOutcome, String> {
    match request.mode {
        ExecutionMode::Conductor => {
            let (tmux_name, wrapped) = wrap_in_tmux_command(&request.session_id, base_spec);
            let out = executor.execute(&wrapped)?;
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
            let out = executor.execute(base_spec)?;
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
