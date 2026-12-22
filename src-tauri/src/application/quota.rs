use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::application::ports::{
    QuotaProbe, QuotaRepository, RepositoryStateReader, SessionLivenessProbe,
};
use crate::application::sessions::{
    launch_with_handoff, LaunchTaskInput, ProviderRuntimeSettings, SessionHandoff,
    SessionUseCaseContext, OPERATOR_STREAM,
};
use crate::domain::handoff::{handoff_filename, render_handoff_markdown, HandoffDraft};
use crate::domain::quota::{format_wait, QuotaBalancer, QuotaState};
use crate::domain::routing::{ProviderProfile, RoutingPolicy, TaskComplexity};
use crate::domain::session::{SessionLogEntry, SessionRecord, SessionStatus};

/// Result of failing over a rate-limited or stalled session to another provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FailoverResult {
    pub handoff_path: String,
    pub previous_provider: String,
    pub new_session: SessionRecord,
}

/// Where the handoff reads the previous session's context from.
pub struct HandoffSources<'a> {
    pub liveness: &'a dyn SessionLivenessProbe,
    pub repository: &'a dyn RepositoryStateReader,
}

/// Log lines inspected when there is no live terminal pane to capture.
const HANDOFF_LOG_ENTRIES: usize = 200;

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Lists live quotas for every configured provider, auto-resetting expired rolling windows.
pub fn list_provider_quotas(
    repo: &dyn QuotaRepository,
    profiles: &[ProviderProfile],
) -> Result<Vec<QuotaState>, String> {
    provider_quotas(repo, profiles, true)
}

fn provider_quotas(
    repo: &dyn QuotaRepository,
    profiles: &[ProviderProfile],
    persist_resets: bool,
) -> Result<Vec<QuotaState>, String> {
    let saved = repo.list()?;
    let now = now_unix();
    let mut result = Vec::with_capacity(profiles.len());
    for profile in profiles {
        if let Some(found) = saved.iter().find(|q| q.provider_id == profile.id) {
            let refreshed = QuotaBalancer::refresh_windows(found, now);
            if persist_resets && &refreshed != found {
                repo.save(&refreshed)?;
            }
            result.push(refreshed);
        } else {
            result.push(QuotaBalancer::initial_for(profile, now));
        }
    }
    Ok(result)
}

/// Updates or resets the remaining 5-hour and weekly quota percentages for a configured provider.
pub fn set_provider_quota(
    repo: &dyn QuotaRepository,
    profiles: &[ProviderProfile],
    provider_id: &str,
    window_5h_pct: u8,
    weekly_pct: Option<u8>,
) -> Result<QuotaState, String> {
    let profile = profiles
        .iter()
        .find(|p| p.id == provider_id)
        .ok_or_else(|| format!("provider '{provider_id}' is not configured"))?;

    let now = now_unix();
    let current = repo
        .find_by_provider(provider_id)?
        .map(|s| QuotaBalancer::refresh_windows(&s, now))
        .unwrap_or_else(|| QuotaBalancer::initial_for(profile, now));
    let target_weekly = weekly_pct.unwrap_or(if window_5h_pct >= 100 {
        100
    } else {
        current.weekly_pct
    });
    let updated = QuotaBalancer::set_window_quotas(&current, window_5h_pct, target_weekly, now);
    repo.save(&updated)?;
    Ok(updated)
}

/// Deducts estimated quota after a session launch (or zeroes on rate-limit).
pub fn record_launch_quota(
    repo: &dyn QuotaRepository,
    profiles: &[ProviderProfile],
    provider_id: &str,
    complexity: TaskComplexity,
    rate_limited: bool,
) -> Result<QuotaState, String> {
    let now = now_unix();
    let current = match repo.find_by_provider(provider_id)? {
        Some(existing) => existing,
        None => {
            let profile = profiles
                .iter()
                .find(|p| p.id == provider_id)
                .ok_or_else(|| format!("provider '{provider_id}' is not configured"))?;
            QuotaBalancer::initial_for(profile, now)
        }
    };
    let updated = QuotaBalancer::record_launch(&current, complexity, rate_limited, now);
    repo.save(&updated)?;
    Ok(updated)
}

/// Probes every enabled provider with a documented CLI quota API and persists live readings.
pub fn sync_live_quotas(
    repo: &dyn QuotaRepository,
    probe: &dyn QuotaProbe,
    profiles: &[ProviderProfile],
    runtime_settings: &[ProviderRuntimeSettings],
) -> Result<Vec<QuotaState>, String> {
    let now = now_unix();
    let mut results = Vec::with_capacity(profiles.len());
    for profile in profiles {
        let existing = repo
            .find_by_provider(&profile.id)?
            .map(|s| QuotaBalancer::refresh_windows(&s, now))
            .unwrap_or_else(|| QuotaBalancer::initial_for(profile, now));

        if !profile.enabled {
            results.push(existing);
            continue;
        }

        let runtime = runtime_settings
            .iter()
            .find(|r| r.provider_id == profile.id);
        let probed = probe
            .probe_provider(
                profile,
                runtime.and_then(|r| r.binary.as_deref()),
                runtime.and_then(|r| r.config_dir.as_deref()),
            )
            .ok()
            .flatten();

        if let Some(reading) = probed {
            let updated = QuotaBalancer::apply_live_reading(&existing, &reading, now);
            repo.save(&updated)?;
            results.push(updated);
        } else {
            results.push(existing);
        }
    }
    Ok(results)
}

/// Returns provider profiles enriched with live persisted quota percentages.
pub fn profiles_with_live_quotas(
    repo: &dyn QuotaRepository,
    profiles: &[ProviderProfile],
) -> Result<Vec<ProviderProfile>, String> {
    let quotas = list_provider_quotas(repo, profiles)?;
    Ok(QuotaBalancer::apply_to_profiles(profiles, &quotas))
}

/// The previous session's terminal pane while it is alive, otherwise its captured agent output.
fn previous_output(
    sources: &HandoffSources<'_>,
    session: &SessionRecord,
    entries: &[SessionLogEntry],
) -> Option<String> {
    let pane = session
        .tmux_session
        .as_deref()
        .filter(|name| sources.liveness.is_tmux_session_alive(name))
        .and_then(|name| sources.liveness.capture_tmux_pane(name).ok())
        .filter(|text| !text.trim().is_empty());
    pane.or_else(|| {
        let lines: Vec<&str> = entries
            .iter()
            // Kleiber's own launch line says nothing about the agent's work.
            .filter(|e| e.stream == "agent" && !e.message.starts_with("Started tmux session"))
            .map(|e| e.message.as_str())
            .collect();
        (!lines.is_empty()).then(|| lines.join("\n"))
    })
}

fn no_alternative_message(quotas: &[QuotaState], now: u64) -> String {
    let reset = match QuotaBalancer::next_available_unix(quotas) {
        Some(at) => format!(
            "The earliest quota resets in {}.",
            format_wait(at.saturating_sub(now))
        ),
        None => "No reset time is known yet.".to_string(),
    };
    format!("Failover is not possible: no other provider has quota left. {reset}")
}

/// Fails a session over to the supported alternative with the most remaining quota:
/// 1. Picks the alternative first, so nothing changes when there is none.
/// 2. Writes a Markdown handoff with the session's real context under `~/.kleiber/handoffs/`, outside the project tree.
/// 3. Marks the replaced provider's quota to 0% and launches a fresh session that receives it.
pub fn failover_session(
    ctx: &SessionUseCaseContext<'_>,
    quota_repo: &dyn QuotaRepository,
    sources: &HandoffSources<'_>,
    session_id: &str,
) -> Result<FailoverResult, String> {
    let old_session = ctx
        .sessions
        .find_by_id(session_id)?
        .ok_or_else(|| format!("session '{session_id}' does not exist"))?;

    let project = ctx
        .projects
        .find_by_id(&old_session.project_id)?
        .ok_or_else(|| format!("project '{}' does not exist", old_session.project_id))?;

    let task = ctx
        .tasks
        .find_by_id(&old_session.task_id)?
        .ok_or_else(|| format!("task '{}' does not exist", old_session.task_id))?;

    // Evaluate live quota without persisting window resets until a replacement is launched.
    let quotas = provider_quotas(quota_repo, ctx.providers, false)?;
    let live_profiles = QuotaBalancer::apply_to_profiles(ctx.providers, &quotas);
    let others: Vec<ProviderProfile> = live_profiles
        .iter()
        .filter(|p| p.id != old_session.provider_id && ctx.runners.supports(&p.kind))
        .cloned()
        .collect();
    let supported_quotas: Vec<QuotaState> = quotas
        .iter()
        .filter(|q| {
            ctx.providers
                .iter()
                .any(|p| p.id == q.provider_id && ctx.runners.supports(&p.kind))
        })
        .cloned()
        .collect();
    let alternate = RoutingPolicy::recommend(task.complexity(), &others)
        .map_err(|_| no_alternative_message(&supported_quotas, now_unix()))?;

    let entries = ctx.logs.read_recent(session_id, HANDOFF_LOG_ENTRIES)?;
    let terminal_output = previous_output(sources, &old_session, &entries);
    let repository_state = sources
        .repository
        .working_state(
            old_session
                .worktree_path
                .as_deref()
                .unwrap_or(project.relative_path()),
        )
        .ok();
    let handoff_md = render_handoff_markdown(&HandoffDraft {
        project_name: project.name(),
        task_id: task.id(),
        task_title: task.title(),
        from_provider: &old_session.provider_name,
        to_provider: &alternate.provider_name,
        reason: "Failover: the previous provider ran out of quota or stopped",
        terminal_output: terminal_output.as_deref(),
        repository_state: repository_state.as_deref(),
        operator_note: entries
            .iter()
            .rev()
            .find(|e| e.stream == OPERATOR_STREAM)
            .map(|e| e.message.as_str()),
    });
    let filename = handoff_filename(task.id(), "failover", now_unix());
    let handoff_path = ctx
        .memory
        .save_handoff_md(project.id(), &filename, &handoff_md)?;

    // Temporarily close the previous Running session so task concurrency allows spawning the
    // replacement; quota is zeroed only after the replacement session actually starts.
    if old_session.status == SessionStatus::Running {
        let mut closed = old_session.clone();
        closed.status = SessionStatus::RateLimited;
        closed.finished_at_unix = Some(now_unix());
        ctx.sessions.save(&closed)?;
    }

    let live_ctx = SessionUseCaseContext {
        providers: &live_profiles,
        ..*ctx
    };
    let launched = launch_with_handoff(
        &live_ctx,
        &LaunchTaskInput {
            task_id: task.id().to_string(),
            mode: old_session.mode,
            required_capabilities: vec![],
            provider_override: Some(alternate.provider_id.clone()),
            initial_message: None,
            resume: false,
        },
        Some(&SessionHandoff {
            markdown: &handoff_md,
            path: &handoff_path,
        }),
    )
    .and_then(|session| match session.status {
        SessionStatus::Failed => Err(session.output_summary),
        _ => Ok(session),
    });
    let new_session = match launched {
        Ok(session) => session,
        Err(error) => {
            // The previous agent is still there; do not leave it marked as closed.
            ctx.sessions.save(&old_session)?;
            return Err(format!(
                "Failover to {} failed: {error} (handoff: {handoff_path})",
                alternate.provider_name
            ));
        }
    };

    // Mark exhausted provider's 5h window at 0% (preserving weekly remaining) now that failover started.
    set_provider_quota(quota_repo, ctx.providers, &old_session.provider_id, 0, None)?;

    ctx.logs.append(
        &new_session.id,
        &SessionLogEntry {
            timestamp_unix: now_unix(),
            stream: "system".to_string(),
            message: format!(
                "Failover: {} replaced by {}. Handoff: {handoff_path}",
                old_session.provider_name, new_session.provider_name
            ),
        },
    )?;

    record_launch_quota(
        quota_repo,
        ctx.providers,
        &new_session.provider_id,
        task.complexity(),
        new_session.status == SessionStatus::RateLimited,
    )?;

    Ok(FailoverResult {
        handoff_path,
        previous_provider: old_session.provider_name,
        new_session,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;
    use crate::application::ports::{
        AgentCommandSpec, AgentRunner, MemoryStore, ProjectRepository, RunnerResolver,
        SessionLivenessProbe, SessionLogStore, SessionOutcome, SessionRepository, SessionRequest,
        TaskRepository,
    };
    use crate::domain::mcp::ZeroBloatMcpSelector;
    use crate::domain::project::{Project, ProjectKind, ProjectPhase};
    use crate::domain::routing::{ModelEffort, ProviderKind};
    use crate::domain::session::{ExecutionMode, SessionLogEntry};
    use crate::domain::task::{KanbanStatus, NewTaskInput, Task, TaskPriority};

    struct FakeQuotaRepo(Mutex<HashMap<String, QuotaState>>);
    impl QuotaRepository for FakeQuotaRepo {
        fn list(&self) -> Result<Vec<QuotaState>, String> {
            Ok(self.0.lock().unwrap().values().cloned().collect())
        }
        fn find_by_provider(&self, provider_id: &str) -> Result<Option<QuotaState>, String> {
            Ok(self.0.lock().unwrap().get(provider_id).cloned())
        }
        fn save(&self, state: &QuotaState) -> Result<(), String> {
            self.0
                .lock()
                .unwrap()
                .insert(state.provider_id.clone(), state.clone());
            Ok(())
        }
    }

    struct FakeProjects(Vec<Project>);
    impl ProjectRepository for FakeProjects {
        fn list(&self) -> Result<Vec<Project>, String> {
            Ok(self.0.clone())
        }
        fn find_by_id(&self, id: &str) -> Result<Option<Project>, String> {
            Ok(self.0.iter().find(|p| p.id() == id).cloned())
        }
        fn save(&self, _: &Project) -> Result<(), String> {
            Ok(())
        }
    }

    struct FakeTasks(Mutex<Vec<Task>>);
    impl TaskRepository for FakeTasks {
        fn list_all(&self) -> Result<Vec<Task>, String> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn list_by_project(&self, pid: &str) -> Result<Vec<Task>, String> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|t| t.project_id() == pid)
                .cloned()
                .collect())
        }
        fn find_by_id(&self, id: &str) -> Result<Option<Task>, String> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .find(|t| t.id() == id)
                .cloned())
        }
        fn save(&self, task: &Task) -> Result<(), String> {
            let mut g = self.0.lock().unwrap();
            g.retain(|t| t.id() != task.id());
            g.push(task.clone());
            Ok(())
        }
    }

    struct FakeSessions(Mutex<Vec<SessionRecord>>);
    impl SessionRepository for FakeSessions {
        fn list(&self, pid: Option<&str>) -> Result<Vec<SessionRecord>, String> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|s| pid.is_none_or(|p| s.project_id == p))
                .cloned()
                .collect())
        }
        fn find_by_id(&self, id: &str) -> Result<Option<SessionRecord>, String> {
            Ok(self.0.lock().unwrap().iter().find(|s| s.id == id).cloned())
        }
        fn save(&self, r: &SessionRecord) -> Result<(), String> {
            let mut g = self.0.lock().unwrap();
            g.retain(|s| s.id != r.id);
            g.push(r.clone());
            Ok(())
        }
    }

    struct FakeHost;
    impl SessionLivenessProbe for FakeHost {
        fn is_tmux_session_alive(&self, _: &str) -> bool {
            false
        }
    }
    impl RepositoryStateReader for FakeHost {
        fn working_state(&self, _: &str) -> Result<String, String> {
            Ok(String::new())
        }
    }

    struct FakeMemory;
    impl MemoryStore for FakeMemory {
        fn read_memory(&self, _: &str) -> Result<Option<String>, String> {
            Ok(Some("# MEMORY.md".into()))
        }
        fn save_memory(&self, _: &str, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn save_kanban_md(&self, _: &str, _: &str) -> Result<String, String> {
            Ok("kanban.md".into())
        }
    }

    struct FakeLogs;
    impl SessionLogStore for FakeLogs {
        fn log_path_for(&self, id: &str) -> String {
            format!("{id}.jsonl")
        }
        fn append(&self, _: &str, _: &SessionLogEntry) -> Result<(), String> {
            Ok(())
        }
        fn read_recent(&self, _: &str, _: usize) -> Result<Vec<SessionLogEntry>, String> {
            Ok(vec![])
        }
    }

    struct FakeRunner(ProviderKind);
    impl AgentRunner for FakeRunner {
        fn provider_kind(&self) -> ProviderKind {
            self.0.clone()
        }
        fn build_command(&self, req: &SessionRequest) -> Result<AgentCommandSpec, String> {
            Ok(AgentCommandSpec {
                program: "cli".into(),
                args: vec![],
                env: vec![],
                working_dir: req.working_dir.clone(),
                command_preview: format!("cli {}", req.recommendation.model),
            })
        }
        fn launch_session(&self, _: &SessionRequest) -> Result<SessionOutcome, String> {
            Ok(SessionOutcome {
                status: SessionStatus::Running,
                exit_code: None,
                tmux_session: Some("kleiber-failover".into()),
                output_summary: "Continued on alternate provider".into(),
                raw_lines: vec!["ok".into()],
            })
        }
    }

    struct FakeResolver {
        claude: FakeRunner,
        agy: FakeRunner,
    }
    impl RunnerResolver for FakeResolver {
        fn resolve(&self, kind: &ProviderKind) -> Result<&dyn AgentRunner, String> {
            match kind {
                ProviderKind::ClaudeCli => Ok(&self.claude),
                ProviderKind::AgyCli => Ok(&self.agy),
                other => Err(format!("no launch adapter for {other:?}")),
            }
        }
    }

    #[test]
    fn tracks_quotas_and_fails_over_rate_limited_session_to_alternate_provider() {
        let profiles = ProviderProfile::default_reference_profiles();
        let quota_repo = FakeQuotaRepo(Mutex::new(HashMap::new()));

        let initial = list_provider_quotas(&quota_repo, &profiles).unwrap();
        assert_eq!(initial.len(), 2);

        let updated =
            set_provider_quota(&quota_repo, &profiles, "antigravity", 85, Some(92)).unwrap();
        assert_eq!(updated.window_5h_pct, 85);
        assert_eq!(updated.weekly_pct, 92);
        assert_eq!(updated.available_pct, 85);
        assert!(set_provider_quota(&quota_repo, &profiles, "missing", 50, None).is_err());

        // Resetting with 100 and weekly_pct=None resets both windows to 100%.
        let reset = set_provider_quota(&quota_repo, &profiles, "antigravity", 100, None).unwrap();
        assert_eq!(reset.window_5h_pct, 100);
        assert_eq!(reset.weekly_pct, 100);

        // Expired windows saved in persistence auto-reset when listing quotas.
        quota_repo
            .save(&QuotaState {
                provider_id: "antigravity".into(),
                available_pct: 10,
                window_5h_pct: 10,
                window_5h_reset_unix: 1,
                weekly_pct: 80,
                weekly_reset_unix: 1,
                sessions_launched: 1,
                rate_limit_hits: 0,
                last_updated_unix: 1,
            })
            .unwrap();
        let refreshed = list_provider_quotas(&quota_repo, &profiles).unwrap();
        assert_eq!(refreshed[0].window_5h_pct, 100);
        assert_eq!(refreshed[0].weekly_pct, 100);

        let project = Project::new(
            "p1",
            "Kleiber",
            "~/Projects/kleiber",
            ProjectKind::GitRepository,
            ProjectPhase::Prioritized,
        )
        .unwrap();
        let task = Task::new(NewTaskInput {
            id: "t1".into(),
            project_id: "p1".into(),
            external_code: None,
            title: "Build failover".into(),
            description: String::new(),
            status: KanbanStatus::InProgress,
            priority: TaskPriority::High,
            complexity: TaskComplexity::Standard,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        })
        .unwrap();
        let old_session = SessionRecord {
            id: "s-old".into(),
            project_id: "p1".into(),
            task_id: "t1".into(),
            provider_id: "antigravity".into(),
            provider_name: "Antigravity (Google AI Pro)".into(),
            provider_kind: ProviderKind::AgyCli,
            model: "gemini-4-carbon-medium".into(),
            effort: ModelEffort::Medium,
            mode: ExecutionMode::Conductor,
            status: SessionStatus::Running,
            allowed_mcps: vec![],
            estimated_mcp_tokens_saved: 38_000,
            rtk_enabled: true,
            log_path: "s-old.jsonl".into(),
            tmux_session: Some("kleiber-s-old".into()),
            command_preview: "agy".into(),
            started_at_unix: 100,
            finished_at_unix: None,
            exit_code: None,
            output_summary: "Quota hit".into(),
            worktree_path: None,
        };

        let projects = FakeProjects(vec![project]);
        let tasks = FakeTasks(Mutex::new(vec![task]));
        let sessions = FakeSessions(Mutex::new(vec![old_session]));
        let resolver = FakeResolver {
            claude: FakeRunner(ProviderKind::ClaudeCli),
            agy: FakeRunner(ProviderKind::AgyCli),
        };
        let mcps = ZeroBloatMcpSelector::default_catalog();
        let ctx = SessionUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &FakeMemory,
            sessions: &sessions,
            logs: &FakeLogs,
            runners: &resolver,
            providers: &profiles,
            runtime_settings: &[],
            mcp_catalog: &mcps,
            rtk_enabled: true,
            worktrees: None,
            attachments: None,
            permission_mode: Default::default(),
        };

        let sources = HandoffSources {
            liveness: &FakeHost,
            repository: &FakeHost,
        };
        let res = failover_session(&ctx, &quota_repo, &sources, "s-old").unwrap();
        assert!(res.handoff_path.contains("t1-failover-"));
        assert_eq!(res.new_session.provider_id, "claude-personal");
        assert_eq!(
            quota_repo
                .find_by_provider("antigravity")
                .unwrap()
                .unwrap()
                .available_pct,
            0
        );
        assert_eq!(
            quota_repo
                .find_by_provider("claude-personal")
                .unwrap()
                .unwrap()
                .available_pct,
            90
        );
        assert_eq!(
            quota_repo
                .find_by_provider("claude-personal")
                .unwrap()
                .unwrap()
                .weekly_pct,
            97
        );
    }

    #[test]
    fn syncs_live_quotas_from_probe_preserving_non_probed_providers() {
        use crate::domain::quota::QuotaReading;

        struct FakeProbe;
        impl QuotaProbe for FakeProbe {
            fn probe_provider(
                &self,
                profile: &ProviderProfile,
                _: Option<&str>,
                _: Option<&str>,
            ) -> Result<Option<QuotaReading>, String> {
                if profile.kind == ProviderKind::AgyCli {
                    Ok(Some(QuotaReading {
                        window_5h_pct: 46,
                        window_5h_reset_unix: 1_900_000_000,
                        weekly_pct: 56,
                        weekly_reset_unix: 1_900_500_000,
                    }))
                } else {
                    Ok(None)
                }
            }
        }

        let profiles = ProviderProfile::default_reference_profiles();
        let quota_repo = FakeQuotaRepo(Mutex::new(HashMap::new()));
        set_provider_quota(&quota_repo, &profiles, "claude-personal", 8, Some(45)).unwrap();

        let synced = sync_live_quotas(&quota_repo, &FakeProbe, &profiles, &[]).unwrap();
        assert_eq!(synced[0].provider_id, "antigravity");
        assert_eq!(synced[0].window_5h_pct, 46);
        assert_eq!(synced[0].weekly_pct, 56);
        assert_eq!(synced[1].provider_id, "claude-personal");
        assert_eq!(synced[1].window_5h_pct, 8);
        assert_eq!(synced[1].weekly_pct, 45);
    }

    #[test]
    fn failover_of_one_session_succeeds_while_sibling_conductor_session_stays_running() {
        let profiles = ProviderProfile::default_reference_profiles();
        let quota_repo = FakeQuotaRepo(Mutex::new(HashMap::new()));
        let project = Project::new(
            "p1",
            "Kleiber",
            "~/Projects/kleiber",
            ProjectKind::GitRepository,
            ProjectPhase::Prioritized,
        )
        .unwrap();
        let task1 = Task::new(NewTaskInput {
            id: "t1".into(),
            project_id: "p1".into(),
            external_code: None,
            title: "Task one".into(),
            description: String::new(),
            status: KanbanStatus::InProgress,
            priority: TaskPriority::High,
            complexity: TaskComplexity::Standard,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        })
        .unwrap();
        let task2 = Task::new(NewTaskInput {
            id: "t2".into(),
            project_id: "p1".into(),
            external_code: None,
            title: "Task two".into(),
            description: String::new(),
            status: KanbanStatus::InProgress,
            priority: TaskPriority::Medium,
            complexity: TaskComplexity::Standard,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        })
        .unwrap();
        let s1 = SessionRecord {
            id: "s1".into(),
            project_id: "p1".into(),
            task_id: "t1".into(),
            provider_id: "antigravity".into(),
            provider_name: "Antigravity (Google AI Pro)".into(),
            provider_kind: ProviderKind::AgyCli,
            model: "gemini-4-carbon-medium".into(),
            effort: ModelEffort::Medium,
            mode: ExecutionMode::Conductor,
            status: SessionStatus::Running,
            allowed_mcps: vec![],
            estimated_mcp_tokens_saved: 38_000,
            rtk_enabled: true,
            log_path: "s1.jsonl".into(),
            tmux_session: Some("kleiber-s1".into()),
            command_preview: "agy".into(),
            started_at_unix: 100,
            finished_at_unix: None,
            exit_code: None,
            output_summary: "Quota hit".into(),
            worktree_path: None,
        };
        let s2 = SessionRecord {
            id: "s2".into(),
            task_id: "t2".into(),
            tmux_session: Some("kleiber-s2".into()),
            started_at_unix: 110,
            output_summary: "Still running".into(),
            worktree_path: None,
            ..s1.clone()
        };

        let projects = FakeProjects(vec![project]);
        let tasks = FakeTasks(Mutex::new(vec![task1, task2]));
        let sessions = FakeSessions(Mutex::new(vec![s1, s2]));
        let resolver = FakeResolver {
            claude: FakeRunner(ProviderKind::ClaudeCli),
            agy: FakeRunner(ProviderKind::AgyCli),
        };
        let mcps = ZeroBloatMcpSelector::default_catalog();
        let ctx = SessionUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &FakeMemory,
            sessions: &sessions,
            logs: &FakeLogs,
            runners: &resolver,
            providers: &profiles,
            runtime_settings: &[],
            mcp_catalog: &mcps,
            rtk_enabled: true,
            worktrees: None,
            attachments: None,
            permission_mode: Default::default(),
        };

        let sources = HandoffSources {
            liveness: &FakeHost,
            repository: &FakeHost,
        };
        let res = failover_session(&ctx, &quota_repo, &sources, "s1").unwrap();
        assert_eq!(res.new_session.task_id, "t1");
        assert_eq!(res.new_session.provider_id, "claude-personal");
        assert_eq!(res.new_session.status, SessionStatus::Running);
        assert!(res.handoff_path.contains("t1-failover-"));

        // Sibling session s2 and task t2 remain running and completely untouched.
        let s2_after = sessions.find_by_id("s2").unwrap().unwrap();
        assert_eq!(s2_after.status, SessionStatus::Running);
        assert_eq!(s2_after.tmux_session.as_deref(), Some("kleiber-s2"));
        assert_eq!(
            tasks.find_by_id("t2").unwrap().unwrap().status(),
            KanbanStatus::InProgress
        );
    }

    #[test]
    fn failover_skips_enabled_providers_where_runner_supports_is_false() {
        use crate::domain::routing::ModelTiers;

        let mut profiles = ProviderProfile::default_reference_profiles();
        profiles[1].available_quota_pct = 70; // claude-personal (supported)
        profiles.push(ProviderProfile {
            id: "openrouter".into(),
            display_name: "OpenRouter".into(),
            kind: ProviderKind::OpenAiCompatibleApi,
            enabled: true,
            available_quota_pct: 100, // higher quota, but unsupported by RunnerResolver
            models: ModelTiers {
                light: "m-light".into(),
                standard: "m-std".into(),
                deep: "m-deep".into(),
            },
        });

        let quota_repo = FakeQuotaRepo(Mutex::new(HashMap::new()));
        set_provider_quota(&quota_repo, &profiles, "antigravity", 55, Some(80)).unwrap();

        let project = Project::new(
            "p1",
            "Kleiber",
            "~/Projects/kleiber",
            ProjectKind::GitRepository,
            ProjectPhase::Prioritized,
        )
        .unwrap();
        let task = Task::new(NewTaskInput {
            id: "t1".into(),
            project_id: "p1".into(),
            external_code: None,
            title: "Skip unsupported provider".into(),
            description: String::new(),
            status: KanbanStatus::InProgress,
            priority: TaskPriority::High,
            complexity: TaskComplexity::Standard,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        })
        .unwrap();
        let old_session = SessionRecord {
            id: "s-old".into(),
            project_id: "p1".into(),
            task_id: "t1".into(),
            provider_id: "antigravity".into(),
            provider_name: "Antigravity (Google AI Pro)".into(),
            provider_kind: ProviderKind::AgyCli,
            model: "gemini-4-carbon-medium".into(),
            effort: ModelEffort::Medium,
            mode: ExecutionMode::Conductor,
            status: SessionStatus::Running,
            allowed_mcps: vec![],
            estimated_mcp_tokens_saved: 0,
            rtk_enabled: true,
            log_path: "s-old.jsonl".into(),
            tmux_session: Some("kleiber-s-old".into()),
            command_preview: "agy".into(),
            started_at_unix: 100,
            finished_at_unix: None,
            exit_code: None,
            output_summary: "Quota hit".into(),
            worktree_path: None,
        };

        let projects = FakeProjects(vec![project]);
        let tasks = FakeTasks(Mutex::new(vec![task]));
        let sessions = FakeSessions(Mutex::new(vec![old_session.clone()]));
        let resolver = FakeResolver {
            claude: FakeRunner(ProviderKind::ClaudeCli),
            agy: FakeRunner(ProviderKind::AgyCli),
        };
        let mcps = ZeroBloatMcpSelector::default_catalog();
        let ctx = SessionUseCaseContext {
            projects: &projects,
            tasks: &tasks,
            memory: &FakeMemory,
            sessions: &sessions,
            logs: &FakeLogs,
            runners: &resolver,
            providers: &profiles,
            runtime_settings: &[],
            mcp_catalog: &mcps,
            rtk_enabled: true,
            worktrees: None,
            attachments: None,
            permission_mode: Default::default(),
        };
        let sources = HandoffSources {
            liveness: &FakeHost,
            repository: &FakeHost,
        };

        let res = failover_session(&ctx, &quota_repo, &sources, "s-old").unwrap();
        assert_eq!(res.new_session.provider_id, "claude-personal");

        // When every supported alternate is out of quota, failover refuses cleanly without
        // touching the active session or zeroing its 5h quota, even if OpenRouter is at 100%.
        let quota_exhausted = FakeQuotaRepo(Mutex::new(HashMap::new()));
        set_provider_quota(&quota_exhausted, &profiles, "antigravity", 55, Some(80)).unwrap();
        set_provider_quota(&quota_exhausted, &profiles, "claude-personal", 0, Some(80)).unwrap();
        let sessions_exhausted = FakeSessions(Mutex::new(vec![old_session]));
        let ctx_exhausted = SessionUseCaseContext {
            sessions: &sessions_exhausted,
            ..ctx
        };
        let err =
            failover_session(&ctx_exhausted, &quota_exhausted, &sources, "s-old").unwrap_err();
        assert!(err.contains("no other provider has quota left"));
        assert_eq!(
            quota_exhausted
                .find_by_provider("antigravity")
                .unwrap()
                .unwrap()
                .window_5h_pct,
            55
        );
    }

    #[test]
    fn failed_failover_launch_preserves_previous_provider_5h_quota_and_session() {
        struct FailingRunner(bool);
        impl AgentRunner for FailingRunner {
            fn provider_kind(&self) -> ProviderKind {
                ProviderKind::ClaudeCli
            }
            fn build_command(&self, req: &SessionRequest) -> Result<AgentCommandSpec, String> {
                Ok(AgentCommandSpec {
                    program: "claude".into(),
                    args: vec![],
                    env: vec![],
                    working_dir: req.working_dir.clone(),
                    command_preview: "claude".into(),
                })
            }
            fn launch_session(&self, _: &SessionRequest) -> Result<SessionOutcome, String> {
                if self.0 {
                    Err("claude binary missing".into())
                } else {
                    Ok(SessionOutcome {
                        status: SessionStatus::Failed,
                        exit_code: Some(1),
                        tmux_session: None,
                        output_summary: "claude exited immediately".into(),
                        raw_lines: vec![],
                    })
                }
            }
        }

        struct FailingAlternateResolver {
            claude: FailingRunner,
            agy: FakeRunner,
        }
        impl RunnerResolver for FailingAlternateResolver {
            fn resolve(&self, kind: &ProviderKind) -> Result<&dyn AgentRunner, String> {
                match kind {
                    ProviderKind::ClaudeCli => Ok(&self.claude),
                    ProviderKind::AgyCli => Ok(&self.agy),
                    other => Err(format!("unsupported {other:?}")),
                }
            }
        }

        for hard_err in [true, false] {
            let profiles = ProviderProfile::default_reference_profiles();
            let quota_repo = FakeQuotaRepo(Mutex::new(HashMap::new()));
            set_provider_quota(&quota_repo, &profiles, "antigravity", 65, Some(80)).unwrap();

            let project = Project::new(
                "p1",
                "Kleiber",
                "~/Projects/kleiber",
                ProjectKind::GitRepository,
                ProjectPhase::Prioritized,
            )
            .unwrap();
            let task = Task::new(NewTaskInput {
                id: "t1".into(),
                project_id: "p1".into(),
                external_code: None,
                title: "Preserve quota on failed failover".into(),
                description: String::new(),
                status: KanbanStatus::InProgress,
                priority: TaskPriority::High,
                complexity: TaskComplexity::Standard,
                verification_command: None,
                depends_on: vec![],
                blocked_by: None,
            })
            .unwrap();
            let old_session = SessionRecord {
                id: "s-old".into(),
                project_id: "p1".into(),
                task_id: "t1".into(),
                provider_id: "antigravity".into(),
                provider_name: "Antigravity (Google AI Pro)".into(),
                provider_kind: ProviderKind::AgyCli,
                model: "gemini-4-carbon-medium".into(),
                effort: ModelEffort::Medium,
                mode: ExecutionMode::Conductor,
                status: SessionStatus::Running,
                allowed_mcps: vec![],
                estimated_mcp_tokens_saved: 0,
                rtk_enabled: true,
                log_path: "s-old.jsonl".into(),
                tmux_session: Some("kleiber-s-old".into()),
                command_preview: "agy".into(),
                started_at_unix: 100,
                finished_at_unix: None,
                exit_code: None,
                output_summary: "Running".into(),
                worktree_path: None,
            };

            let projects = FakeProjects(vec![project]);
            let tasks = FakeTasks(Mutex::new(vec![task]));
            let sessions = FakeSessions(Mutex::new(vec![old_session]));
            let resolver = FailingAlternateResolver {
                claude: FailingRunner(hard_err),
                agy: FakeRunner(ProviderKind::AgyCli),
            };
            let mcps = ZeroBloatMcpSelector::default_catalog();
            let ctx = SessionUseCaseContext {
                projects: &projects,
                tasks: &tasks,
                memory: &FakeMemory,
                sessions: &sessions,
                logs: &FakeLogs,
                runners: &resolver,
                providers: &profiles,
                runtime_settings: &[],
                mcp_catalog: &mcps,
                rtk_enabled: true,
                worktrees: None,
                attachments: None,
                permission_mode: Default::default(),
            };
            let sources = HandoffSources {
                liveness: &FakeHost,
                repository: &FakeHost,
            };

            let err = failover_session(&ctx, &quota_repo, &sources, "s-old").unwrap_err();
            if hard_err {
                assert!(err.contains("claude binary missing"));
            } else {
                assert!(err.contains("claude exited immediately"));
            }

            let restored = sessions.find_by_id("s-old").unwrap().unwrap();
            assert_eq!(restored.status, SessionStatus::Running);
            assert!(restored.finished_at_unix.is_none());

            let preserved_quota = quota_repo.find_by_provider("antigravity").unwrap().unwrap();
            assert_eq!(preserved_quota.window_5h_pct, 65);
            assert_eq!(preserved_quota.weekly_pct, 80);
            assert_eq!(preserved_quota.available_pct, 65);
        }
    }
}
