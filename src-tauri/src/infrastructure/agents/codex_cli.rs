use std::fs;
use std::path::Path;
use std::sync::Arc;

use crate::application::ports::{AgentCommandSpec, AgentRunner, SessionOutcome, SessionRequest};
use crate::domain::mcp::McpServerSpec;
use crate::domain::permission::TerminalPermissionMode;
use crate::domain::routing::{ModelEffort, ProviderKind};
use crate::domain::session::ExecutionMode;
use crate::infrastructure::agents::executor::{
    format_command_preview, ProcessExecutor, SystemProcessExecutor,
};
use crate::infrastructure::agents::launch::launch_spec;
use crate::infrastructure::agents::mcp_stdio::stdio_command;
use crate::infrastructure::agents::process_registry::SESSION_ID_ENV;
use crate::infrastructure::config::expand_user_path;

/// Prompt sent when an unattended resume carries no operator note.
const DEFAULT_RESUME_PROMPT: &str = "Continue the previous session and complete the task.";

/// Adapter for OpenAI Codex CLI (`codex`), signed in with a ChatGPT subscription or an API key.
/// The profile directory maps to `CODEX_HOME`, so several accounts can live side by side.
pub struct CodexCliAdapter {
    executor: Arc<dyn ProcessExecutor>,
}

impl CodexCliAdapter {
    pub fn new() -> Self {
        Self::with_executor(Arc::new(SystemProcessExecutor))
    }

    pub fn with_executor(executor: Arc<dyn ProcessExecutor>) -> Self {
        Self { executor }
    }

    fn effort_value(effort: ModelEffort) -> &'static str {
        match effort {
            ModelEffort::Low => "low",
            ModelEffort::Medium => "medium",
            ModelEffort::High => "high",
        }
    }

    fn permission_flags(mode: TerminalPermissionMode) -> &'static [&'static str] {
        match mode {
            TerminalPermissionMode::Ask => &[],
            TerminalPermissionMode::Auto => &[
                "--sandbox",
                "workspace-write",
                "--ask-for-approval",
                "on-request",
            ],
            TerminalPermissionMode::Skip => &["--dangerously-bypass-approvals-and-sandbox"],
        }
    }

    /// Model, effort and MCP overrides shared by every invocation.
    fn common_args(request: &SessionRequest) -> Vec<String> {
        let mut args = vec![
            "-m".to_string(),
            request.recommendation.model.clone(),
            "-c".to_string(),
            format!(
                "model_reasoning_effort=\"{}\"",
                Self::effort_value(request.recommendation.effort)
            ),
        ];
        if let Some(servers) = codex_mcp_override(
            request.provider_config_dir.as_deref(),
            &request.working_dir,
            &request.allowed_mcps,
            &request.mcp_servers,
        ) {
            args.push("-c".to_string());
            args.push(format!("mcp_servers={servers}"));
        }
        args
    }

    fn resume_note(request: &SessionRequest) -> Option<String> {
        request
            .resume_message
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    }
}

/// MCP servers configured in one Codex `config.toml`.
fn configured_mcp_servers(config: &Path) -> toml::Table {
    fs::read_to_string(config)
        .ok()
        .and_then(|raw| raw.parse::<toml::Table>().ok())
        .and_then(|mut table| match table.remove("mcp_servers") {
            Some(toml::Value::Table(servers)) => Some(servers),
            _ => None,
        })
        .unwrap_or_default()
}

/// Zero-bloat MCP: inline table that turns off every configured server the task did not select
/// and adds the selected catalog servers.
///
/// Codex merges `-c` tables into its configuration, so an empty table would disable nothing.
/// Each disabled entry repeats its transport because Codex rejects an entry without one, which
/// is what a project-level server of an untrusted folder would otherwise become.
pub fn codex_mcp_override(
    config_dir: Option<&str>,
    working_dir: &str,
    allowed_mcps: &[String],
    mcp_servers: &[McpServerSpec],
) -> Option<String> {
    let codex_home = match config_dir.filter(|s| !s.trim().is_empty()) {
        Some(dir) => Some(expand_user_path(dir)),
        None => dirs::home_dir().map(|home| home.join(".codex")),
    };
    let mut configured = codex_home
        .map(|home| configured_mcp_servers(&home.join("config.toml")))
        .unwrap_or_default();
    configured.extend(configured_mcp_servers(
        &expand_user_path(working_dir).join(".codex/config.toml"),
    ));

    let runnable: Vec<(&str, (String, Vec<String>))> = mcp_servers
        .iter()
        .filter_map(|server| Some((server.name.as_str(), stdio_command(server)?)))
        .collect();
    let mut servers = toml::Table::new();
    for (name, server) in &configured {
        let kept = allowed_mcps
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(name))
            && !runnable
                .iter()
                .any(|(own, _)| own.eq_ignore_ascii_case(name));
        let transport = ["command", "url"]
            .into_iter()
            .find_map(|key| Some((key, server.get(key)?.clone())));
        if let (false, Some((key, value))) = (kept, transport) {
            let mut entry = toml::Table::new();
            entry.insert(key.to_string(), value);
            entry.insert("enabled".to_string(), false.into());
            servers.insert(name.clone(), entry.into());
        }
    }
    for (name, (command, args)) in runnable {
        let mut entry = toml::Table::new();
        entry.insert("command".to_string(), command.into());
        entry.insert("args".to_string(), args.into());
        // Codex accepts only these characters in server names. A configured server of the same
        // name stays off, so its settings never mix with the catalog's.
        let mut own_name: String = name
            .chars()
            .map(|c| match c {
                c if c.is_ascii_alphanumeric() || c == '-' || c == '_' => c,
                _ => '-',
            })
            .collect();
        while servers.contains_key(&own_name) || configured.contains_key(&own_name) {
            own_name.push_str("-kleiber");
        }
        servers.insert(own_name, entry.into());
    }
    (!servers.is_empty()).then(|| toml::Value::Table(servers).to_string())
}

impl Default for CodexCliAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl AgentRunner for CodexCliAdapter {
    fn provider_kind(&self) -> ProviderKind {
        ProviderKind::CodexCli
    }

    fn build_command(&self, request: &SessionRequest) -> Result<AgentCommandSpec, String> {
        let program = request
            .provider_binary
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("codex")
            .to_string();

        let mut env = Vec::new();
        if let Some(home) = request
            .provider_config_dir
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            env.push((
                "CODEX_HOME".to_string(),
                expand_user_path(home).display().to_string(),
            ));
        }

        let mut args = Vec::new();
        let prompt = match request.mode {
            ExecutionMode::Orchestrator => {
                args.push("exec".to_string());
                if request.resume {
                    args.push("resume".to_string());
                    args.push("--last".to_string());
                    // `exec resume` has no --sandbox flag; the config key does the same.
                    args.push("-c".to_string());
                    args.push("sandbox_mode=\"workspace-write\"".to_string());
                } else {
                    args.push("--sandbox".to_string());
                    args.push("workspace-write".to_string());
                }
                args.push("--json".to_string());
                // Non-code workspaces are not Git repositories.
                args.push("--skip-git-repo-check".to_string());
                args.extend(Self::common_args(request));
                Some(if request.resume {
                    Self::resume_note(request).unwrap_or_else(|| DEFAULT_RESUME_PROMPT.to_string())
                } else {
                    request.context_pack_md.clone()
                })
            }
            ExecutionMode::Conductor => {
                if request.resume {
                    args.push("resume".to_string());
                    args.push("--last".to_string());
                }
                args.extend(
                    Self::permission_flags(request.permission_mode)
                        .iter()
                        .map(|flag| flag.to_string()),
                );
                args.extend(Self::common_args(request));
                if request.resume {
                    Self::resume_note(request)
                } else {
                    Some(request.context_pack_md.clone())
                }
            }
        };
        if let Some(prompt) = prompt {
            // A brief or note starting with `-` must never be read as a flag.
            args.push("--".to_string());
            args.push(prompt);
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
        launch_spec(self.executor.as_ref(), request, &base_spec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::routing::ModelRecommendation;
    use crate::domain::session::SessionStatus;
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

    fn stub(exit_code: i32, stdout: &str, stderr: &str) -> CodexCliAdapter {
        CodexCliAdapter::with_executor(Arc::new(StubExec {
            exit_code,
            stdout: stdout.into(),
            stderr: stderr.into(),
        }))
    }

    fn sample_request(mode: ExecutionMode) -> SessionRequest {
        SessionRequest {
            session_id: "test-codex".into(),
            working_dir: "~/Projects/demo".into(),
            mode,
            recommendation: ModelRecommendation {
                provider_id: "codex".into(),
                provider_name: "Codex CLI (ChatGPT)".into(),
                provider_kind: ProviderKind::CodexCli,
                model: "gpt-test".into(),
                effort: ModelEffort::Medium,
                reason: "Standard task".into(),
            },
            context_pack_md: "# Brief".into(),
            allowed_mcps: vec![],
            mcp_servers: vec![],
            rtk_enabled: true,
            provider_binary: None,
            provider_config_dir: None,
            resume: false,
            resume_message: None,
            permission_mode: Default::default(),
        }
    }

    fn args_of(request: &SessionRequest) -> Vec<String> {
        CodexCliAdapter::new().build_command(request).unwrap().args
    }

    fn prompt_after_separator(args: &[String]) -> Option<&str> {
        let sep = args.iter().position(|a| a == "--")?;
        assert_eq!(sep + 2, args.len(), "the prompt must be the last argument");
        Some(args[sep + 1].as_str())
    }

    #[test]
    fn starts_an_interactive_codex_session_with_model_effort_and_brief() {
        let adapter = stub(0, "", "");
        assert_eq!(adapter.provider_kind(), ProviderKind::CodexCli);
        let request = sample_request(ExecutionMode::Conductor);
        let spec = adapter.build_command(&request).unwrap();
        assert_eq!(spec.program, "codex");
        assert_eq!(spec.working_dir, "~/Projects/demo");
        assert_eq!(&spec.args[..2], ["-m", "gpt-test"]);
        assert!(spec
            .args
            .contains(&"model_reasoning_effort=\"medium\"".to_string()));
        assert!(!spec.args.contains(&"exec".to_string()));
        assert_eq!(prompt_after_separator(&spec.args), Some("# Brief"));

        let outcome = adapter.launch_session(&request).unwrap();
        assert_eq!(outcome.status, SessionStatus::Running);
        assert!(outcome.tmux_session.is_some());
    }

    #[test]
    fn disables_every_unselected_mcp_and_adds_the_selected_ones() {
        let dir = std::env::temp_dir().join(format!("kleiber-codex-mcp-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (home, project) = (dir.join("home"), dir.join("project"));
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(project.join(".codex")).unwrap();
        let mut request = sample_request(ExecutionMode::Conductor);
        request.provider_config_dir = Some(home.display().to_string());
        request.working_dir = project.display().to_string();
        let mcp_override = |request: &SessionRequest| {
            codex_mcp_override(
                request.provider_config_dir.as_deref(),
                &request.working_dir,
                &request.allowed_mcps,
                &request.mcp_servers,
            )
        };
        assert_eq!(mcp_override(&request), None);

        fs::write(
            home.join("config.toml"),
            "[mcp_servers.docs]\ncommand = \"npx\"\nargs = [\"docs\"]\n\
             [mcp_servers.tracker]\nurl = \"https://example.test\"\n",
        )
        .unwrap();
        fs::write(
            project.join(".codex/config.toml"),
            "[mcp_servers.local]\ncommand = \"local\"\n",
        )
        .unwrap();
        let overrides = |request: &SessionRequest| {
            let raw = format!("mcp_servers={}", mcp_override(request).unwrap());
            assert!(args_of(request).contains(&raw));
            raw.parse::<toml::Table>().unwrap()["mcp_servers"].clone()
        };

        let none = overrides(&request);
        assert_eq!(none.as_table().unwrap().len(), 3);
        for (name, key) in [
            ("docs", "command"),
            ("tracker", "url"),
            ("local", "command"),
        ] {
            assert_eq!(none[name]["enabled"].as_bool(), Some(false));
            assert!(none[name].get(key).is_some());
        }

        // Catalog metadata without a command refers to a server Codex already knows.
        request.allowed_mcps = vec!["Docs".into()];
        let kept = overrides(&request);
        assert!(kept.get("docs").is_none());
        assert_eq!(kept["tracker"]["enabled"].as_bool(), Some(false));

        // A runnable catalog server never inherits a configured one with the same name.
        request.allowed_mcps = vec!["tracker".into()];
        request.mcp_servers = vec![McpServerSpec {
            name: "tracker".into(),
            capabilities: vec![],
            estimated_schema_tokens: 0,
            projects: vec![],
            command: Some("uvx".into()),
            args: vec!["mcp-tracker".into(), "say \"hi\"\nbye".into()],
            env_file: None,
        }];
        let added = overrides(&request);
        assert_eq!(added["tracker"]["enabled"].as_bool(), Some(false));
        assert_eq!(added["tracker-kleiber"]["command"].as_str(), Some("uvx"));
        assert_eq!(
            added["tracker-kleiber"]["args"][1].as_str(),
            Some("say \"hi\"\nbye")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn runs_unattended_sessions_with_codex_exec_json_in_a_writable_sandbox() {
        let request = sample_request(ExecutionMode::Orchestrator);
        let args = args_of(&request);
        assert_eq!(&args[..3], ["exec", "--sandbox", "workspace-write"]);
        assert!(args.contains(&"--json".to_string()));
        assert!(args.contains(&"--skip-git-repo-check".to_string()));
        assert_eq!(prompt_after_separator(&args), Some("# Brief"));

        let done = stub(0, "{\"type\":\"turn.completed\"}\n", "")
            .launch_session(&request)
            .unwrap();
        assert_eq!(done.status, SessionStatus::Completed);
        assert_eq!(done.output_summary, "{\"type\":\"turn.completed\"}");

        let failed = stub(1, "", "not logged in")
            .launch_session(&request)
            .unwrap();
        assert_eq!(failed.status, SessionStatus::Failed);
        assert_eq!(failed.exit_code, Some(1));
    }

    #[test]
    fn resumes_the_latest_codex_conversation_in_both_modes() {
        let mut conductor = sample_request(ExecutionMode::Conductor);
        conductor.resume = true;
        let args = args_of(&conductor);
        assert_eq!(&args[..2], ["resume", "--last"]);
        assert!(!args.contains(&"# Brief".to_string()));
        assert_eq!(prompt_after_separator(&args), None);

        conductor.resume_message = Some("  -check the gate  ".into());
        assert_eq!(
            prompt_after_separator(&args_of(&conductor)),
            Some("-check the gate")
        );

        let mut unattended = sample_request(ExecutionMode::Orchestrator);
        unattended.resume = true;
        let args = args_of(&unattended);
        assert_eq!(&args[..3], ["exec", "resume", "--last"]);
        assert!(args.contains(&"sandbox_mode=\"workspace-write\"".to_string()));
        assert!(!args.contains(&"--sandbox".to_string()));
        assert_eq!(prompt_after_separator(&args), Some(DEFAULT_RESUME_PROMPT));
    }

    #[test]
    fn maps_permission_modes_to_interactive_launches_only() {
        use TerminalPermissionMode::{Ask, Auto, Skip};
        let args = |mode, permission| {
            let mut request = sample_request(mode);
            request.permission_mode = permission;
            args_of(&request)
        };
        assert!(!args(ExecutionMode::Conductor, Ask).contains(&"--sandbox".to_string()));
        let auto = args(ExecutionMode::Conductor, Auto);
        assert_eq!(
            &auto[..4],
            [
                "--sandbox",
                "workspace-write",
                "--ask-for-approval",
                "on-request"
            ]
        );
        assert!(args(ExecutionMode::Conductor, Skip)
            .contains(&"--dangerously-bypass-approvals-and-sandbox".to_string()));
        for permission in [Auto, Skip] {
            assert_eq!(
                args(ExecutionMode::Orchestrator, permission),
                args(ExecutionMode::Orchestrator, Ask)
            );
        }
    }

    #[test]
    fn uses_the_profile_binary_and_codex_home_and_keeps_requested_mcps() {
        let mut request = sample_request(ExecutionMode::Conductor);
        request.provider_binary = Some("/opt/bin/codex".into());
        request.provider_config_dir = Some("/tmp/codex-work".into());
        request.allowed_mcps = vec!["github".into()];
        request.recommendation.effort = ModelEffort::High;
        let spec = CodexCliAdapter::default().build_command(&request).unwrap();
        assert_eq!(spec.program, "/opt/bin/codex");
        assert_eq!(
            spec.env[0],
            ("CODEX_HOME".to_string(), "/tmp/codex-work".to_string())
        );
        assert!(spec.command_preview.contains("CODEX_HOME"));
        assert!(!spec.command_preview.contains(SESSION_ID_ENV));
        assert!(spec
            .env
            .iter()
            .any(|(k, v)| k == SESSION_ID_ENV && v == "test-codex"));
        assert!(!spec.args.contains(&"mcp_servers={}".to_string()));
        assert!(spec
            .args
            .contains(&"model_reasoning_effort=\"high\"".to_string()));

        request.recommendation.effort = ModelEffort::Low;
        assert!(args_of(&request).contains(&"model_reasoning_effort=\"low\"".to_string()));
    }

    #[test]
    fn signin_spec_matches_task_execution_codex_home_and_default_fallback() {
        use crate::application::readiness::build_signin_spec;
        use crate::application::sessions::ProviderRuntimeSettings;
        use crate::domain::routing::{ModelTiers, ProviderProfile};

        let profiles = vec![ProviderProfile {
            id: "codex-work".into(),
            display_name: "Codex Work".into(),
            kind: ProviderKind::CodexCli,
            enabled: true,
            available_quota_pct: 100,
            models: ModelTiers {
                light: "mini".into(),
                standard: "gpt-test".into(),
                deep: "pro".into(),
            },
        }];
        let runtimes = vec![ProviderRuntimeSettings {
            provider_id: "codex-work".into(),
            binary: Some("/opt/bin/codex".into()),
            config_dir: Some("~/.codex-work".into()),
        }];

        let expanded = expand_user_path("~/.codex-work").display().to_string();
        let signin = build_signin_spec(&profiles, &runtimes, "codex-work", Some(expanded)).unwrap();

        let mut request = sample_request(ExecutionMode::Conductor);
        request.recommendation.provider_id = "codex-work".into();
        request.provider_binary = runtimes[0].binary.clone();
        request.provider_config_dir = runtimes[0].config_dir.clone();
        let task_spec = CodexCliAdapter::default().build_command(&request).unwrap();
        let task_account_env: Vec<(String, String)> = task_spec
            .env
            .into_iter()
            .filter(|(k, _)| k != SESSION_ID_ENV)
            .collect();

        assert_eq!(signin.program, task_spec.program);
        assert_eq!(signin.args, vec!["login"]);
        assert_eq!(signin.env, task_account_env);

        let default_signin = build_signin_spec(&profiles, &[], "codex-work", None).unwrap();
        let mut default_request = sample_request(ExecutionMode::Conductor);
        default_request.recommendation.provider_id = "codex-work".into();
        let default_task_spec = CodexCliAdapter::default()
            .build_command(&default_request)
            .unwrap();
        let default_task_env: Vec<(String, String)> = default_task_spec
            .env
            .into_iter()
            .filter(|(k, _)| k != SESSION_ID_ENV)
            .collect();
        assert!(default_signin.env.is_empty());
        assert_eq!(default_signin.env, default_task_env);

        let blank_runtimes = vec![ProviderRuntimeSettings {
            provider_id: "codex-work".into(),
            binary: Some("   ".into()),
            config_dir: Some("   ".into()),
        }];
        let blank_signin =
            build_signin_spec(&profiles, &blank_runtimes, "codex-work", Some("   ".into()))
                .unwrap();
        default_request.provider_binary = Some("   ".into());
        default_request.provider_config_dir = Some("   ".into());
        let blank_task_spec = CodexCliAdapter::default()
            .build_command(&default_request)
            .unwrap();
        let blank_task_env: Vec<(String, String)> = blank_task_spec
            .env
            .into_iter()
            .filter(|(k, _)| k != SESSION_ID_ENV)
            .collect();
        assert_eq!(blank_signin.program, "codex");
        assert_eq!(blank_signin.program, blank_task_spec.program);
        assert!(blank_signin.env.is_empty());
        assert_eq!(blank_signin.env, blank_task_env);
    }
}
