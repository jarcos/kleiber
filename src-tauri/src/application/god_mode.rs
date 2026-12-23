//! God Mode use cases: scheduling ticks, unattended task execution, the kill switch, human
//! input requests, per-project opt-out, restart reconciliation, and the audit trail.
//!
//! Reuses the existing building blocks instead of duplicating them: `launch_task_session`
//! (fresh-context packs, concurrency policy, worktree isolation), quota balancing and the
//! router, `.gate` verification, telemetry, `block_task`, and the `Notifier` port (ntfy).

use std::collections::HashSet;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::application::improvement::record_session_telemetry;
use crate::application::kanban::block_task;
use crate::application::ports::{
    Clock, GateRunner, GodModeSettingsRepository, InputRequestRepository, ManualSessionController,
    Notifier, QuotaRepository, SessionLogStore, SessionRepository, SessionTerminator,
    TaskRepository, TelemetryRepository,
};
use crate::application::quota::{
    profiles_with_live_quotas, record_launch_quota, set_provider_quota,
};
use crate::application::sessions::{launch_task_session, LaunchTaskInput, SessionUseCaseContext};
use crate::application::verification::verify_session;
use crate::application::worktrees::{release_session_worktree, WorktreeRelease};
use crate::domain::gate::CompletionRule;
use crate::domain::god_mode::{
    classify_manual_pane, detect_needs_input, pane_fingerprint, render_operator_answers,
    unattended_brief_note, AttemptDecision, AttemptSignal, AuditEventKind, DecisionEngine,
    GodModeAuditEvent, GodModeCandidate, GodModeEligibility, GodModeOutcomePolicy, GodModeSnapshot,
    GodModeState, InFlightTask, InputRequest, LaunchDecision, ManualPaneAssessment,
    ManualSessionActivity, ManualSessionRow, NeedsInputKind, RunningSlot,
};
use crate::domain::routing::{ProviderProfile, RoutingError, RoutingPolicy};
use crate::domain::session::{
    strip_ansi_and_osc, ExecutionMode, SessionLogEntry, SessionRecord, SessionStatus,
};
use crate::domain::task::{KanbanStatus, Task};

/// Reserved log id: the audit trail lives in `~/.kleiber/logs/god-mode.jsonl`.
pub const GOD_MODE_AUDIT_LOG_ID: &str = "god-mode";
/// Minimum age of a live manual session before God Mode may auto-close it on an idle green `.gate`.
pub const MANUAL_SUPERVISION_GRACE_SECS: u64 = 30;

/// Dependencies of every God Mode use case, wired at the composition root.
pub struct GodModeContext<'a> {
    /// Session context; `providers` holds the configured (not yet quota-enriched) profiles.
    pub session: SessionUseCaseContext<'a>,
    pub quotas: &'a dyn QuotaRepository,
    pub gate_runner: &'a dyn GateRunner,
    pub telemetry: &'a dyn TelemetryRepository,
    pub notifier: &'a dyn Notifier,
    pub settings: &'a dyn GodModeSettingsRepository,
    pub inputs: &'a dyn InputRequestRepository,
    pub terminator: &'a dyn SessionTerminator,
    pub manual: &'a dyn ManualSessionController,
    pub engine: &'a dyn DecisionEngine,
    pub clock: &'a dyn Clock,
}

/// Final result of an unattended task run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GodModeTaskOutcome {
    Done,
    HumanReview,
    NeedsInput,
    Cancelled,
}

/// Report of one unattended task run (possibly several attempts).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GodModeTaskReport {
    pub task_id: String,
    pub outcome: GodModeTaskOutcome,
    pub attempts: u8,
    pub session_ids: Vec<String>,
    pub detail: String,
    pub worktree: Option<WorktreeRelease>,
}

/// Result of the kill switch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StopAllReport {
    pub stopped_tasks: Vec<String>,
    pub terminated_sessions: Vec<String>,
}

/// A God Mode task currently running, with a link to its session log and latest activity line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GodModeRunningRow {
    pub task: InFlightTask,
    pub log_path: Option<String>,
    #[serde(default)]
    pub last_activity: Option<String>,
}

/// Read model behind the God Mode view, header indicator and tray.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GodModeOverview {
    pub snapshot: GodModeSnapshot,
    pub running: Vec<GodModeRunningRow>,
    #[serde(default)]
    pub manual_sessions: Vec<ManualSessionRow>,
    #[serde(default)]
    pub manual_active_count: usize,
    pub queued: Vec<GodModeCandidate>,
    pub waiting: Vec<InputRequest>,
    pub excluded_project_ids: Vec<String>,
}

/// Outcome of supervising one live manual (`Conductor`) session during a God Mode pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManualSupervisionAction {
    ClosedDone {
        session_id: String,
        task_id: String,
    },
    Escalated {
        session_id: String,
        task_id: String,
        request_id: String,
    },
    ResumedWorking {
        session_id: String,
        task_id: String,
    },
}

fn lock(state: &Mutex<GodModeState>) -> Result<std::sync::MutexGuard<'_, GodModeState>, String> {
    state
        .lock()
        .map_err(|_| "God Mode state lock is poisoned".to_string())
}

/// Appends one event to the God Mode `.jsonl` audit trail.
pub fn audit(logs: &dyn SessionLogStore, event: &GodModeAuditEvent) -> Result<(), String> {
    let message = serde_json::to_string(event).map_err(|e| e.to_string())?;
    logs.append(
        GOD_MODE_AUDIT_LOG_ID,
        &SessionLogEntry {
            timestamp_unix: event.timestamp_unix,
            stream: "god-mode".to_string(),
            message,
        },
    )
}

/// Turns God Mode on or off. Turning it off stops new launches; running tasks finish.
pub fn set_god_mode_enabled(
    ctx: &GodModeContext<'_>,
    state: &Mutex<GodModeState>,
    enabled: bool,
) -> Result<GodModeSnapshot, String> {
    let snapshot = {
        let mut guard = lock(state)?;
        if enabled {
            guard.turn_on();
        } else {
            guard.turn_off();
        }
        guard.snapshot()
    };
    let (kind, reason) = if enabled {
        (AuditEventKind::Enabled, "God Mode turned on.")
    } else {
        (
            AuditEventKind::Disabled,
            "God Mode turned off; running tasks finish, no new launches.",
        )
    };
    audit(
        ctx.session.logs,
        &GodModeAuditEvent::global(kind, reason, ctx.clock.now_unix()),
    )?;
    Ok(snapshot)
}

fn eligible_candidates(ctx: &GodModeContext<'_>) -> Result<Vec<GodModeCandidate>, String> {
    let projects = ctx.session.projects.list()?;
    // Age order, never the manual task-list order: unattended picking stays
    // priority → fair project spread → age.
    let tasks = ctx.session.tasks.list_all_by_age()?;
    let excluded: HashSet<String> = ctx.settings.excluded_project_ids()?.into_iter().collect();
    Ok(GodModeEligibility::candidates(&projects, &tasks, &excluded))
}

fn live_profiles(ctx: &GodModeContext<'_>) -> Result<Vec<ProviderProfile>, String> {
    profiles_with_live_quotas(ctx.quotas, ctx.session.providers)
}

fn launchable_live_profiles(ctx: &GodModeContext<'_>) -> Result<Vec<ProviderProfile>, String> {
    Ok(live_profiles(ctx)?
        .into_iter()
        .filter(|p| ctx.session.runners.supports(&p.kind))
        .collect())
}

fn inspect_manual_pane(
    manual: &dyn ManualSessionController,
    tmux_session: &str,
) -> (ManualPaneAssessment, String) {
    match manual.capture_pane(tmux_session) {
        Ok(pane) => (classify_manual_pane(&pane), pane_fingerprint(&pane)),
        Err(_) => (
            ManualPaneAssessment {
                activity: ManualSessionActivity::Working,
                summary: "Live terminal session.".to_string(),
                waiting_reason: None,
                needs_human_decision: false,
                has_agent_output: false,
            },
            String::new(),
        ),
    }
}

/// One scheduler tick: asks the decision engine for launches until the global limit, the
/// per-project rule, the queue or quota stops it. Returns the launches to dispatch.
///
/// Manual (`Conductor` / `tmux`) sessions only count toward the global concurrency limit while
/// they are actively working — idle or waiting manual sessions never starve God Mode's queue.
pub fn plan_god_mode_tick(
    ctx: &GodModeContext<'_>,
    state: &Mutex<GodModeState>,
) -> Result<Vec<LaunchDecision>, String> {
    if !lock(state)?.is_enabled() {
        return Ok(Vec::new());
    }
    let providers = launchable_live_profiles(ctx)?;
    let all_running: Vec<SessionRecord> = ctx
        .session
        .sessions
        .list(None)?
        .into_iter()
        .filter(|s| s.status == SessionStatus::Running)
        .collect();
    let live_task_ids: HashSet<&str> = all_running.iter().map(|s| s.task_id.as_str()).collect();
    let candidates: Vec<GodModeCandidate> = eligible_candidates(ctx)?
        .into_iter()
        .filter(|c| !live_task_ids.contains(c.task_id.as_str()))
        .collect();
    let mut running = Vec::new();
    for session in &all_running {
        let occupies_slot = match session.tmux_session.as_deref() {
            Some(tmux) => inspect_manual_pane(ctx.manual, tmux)
                .0
                .activity
                .occupies_concurrency_slot(),
            None => true,
        };
        if occupies_slot {
            running.push(RunningSlot {
                project_id: session.project_id.clone(),
                task_id: session.task_id.clone(),
                god_mode: false,
            });
        }
    }
    let now = ctx.clock.now_unix();

    let (launches, idle_before, idle_after) = {
        let mut guard = lock(state)?;
        let before = guard.snapshot().idle_reason;
        let launches = guard.plan_launches(ctx.engine, &candidates, &providers, &running, now);
        (launches, before, guard.snapshot().idle_reason)
    };

    for launch in &launches {
        audit(ctx.session.logs, &GodModeAuditEvent::decision(launch, now))?;
    }
    if let Some(reason) = idle_after.filter(|r| Some(*r) != idle_before) {
        audit(
            ctx.session.logs,
            &GodModeAuditEvent::global(AuditEventKind::Idle, reason.describe(), now),
        )?;
    }
    Ok(launches)
}

fn escalate_manual_session(
    ctx: &GodModeContext<'_>,
    session: &SessionRecord,
    task: &Task,
    kind: NeedsInputKind,
    reason: &str,
    question: &str,
) -> Result<ManualSupervisionAction, String> {
    let now = ctx.clock.now_unix();
    let request = InputRequest::open(task.id(), task.project_id(), kind, reason, question, now)
        .map_err(|e| e.to_string())?;
    ctx.inputs.save_input_request(&request)?;
    block_task(ctx.session.tasks, task.id(), &request.blocker_text())?;
    let _ = ctx.notifier.notify(
        &format!("Kleiber God Mode: {}", kind.label()),
        &format!("{}: {}", task.title(), request.question),
        "high",
    );
    audit(
        ctx.session.logs,
        &GodModeAuditEvent {
            session_id: Some(session.id.clone()),
            outcome: Some(request.id.clone()),
            ..GodModeAuditEvent::for_task(
                AuditEventKind::Escalated,
                task.id(),
                task.project_id(),
                reason,
                now,
            )
        },
    )?;
    Ok(ManualSupervisionAction::Escalated {
        session_id: session.id.clone(),
        task_id: task.id().to_string(),
        request_id: request.id,
    })
}

/// Supervises live manual (`Conductor` / `tmux`) sessions while God Mode is enabled:
/// - Escalates sessions waiting for user input or confirmation to `Needs input`.
/// - Runs `.gate` once per idle pane fingerprint: closes the task and cleans up `tmux` on green,
///   or escalates red/unverified/decision-required sessions to `Needs input`.
pub fn supervise_manual_sessions(
    ctx: &GodModeContext<'_>,
    state: &Mutex<GodModeState>,
) -> Result<Vec<ManualSupervisionAction>, String> {
    if !lock(state)?.is_enabled() {
        return Ok(Vec::new());
    }
    let live_manual: Vec<SessionRecord> = ctx
        .session
        .sessions
        .list(None)?
        .into_iter()
        .filter(|s| s.status == SessionStatus::Running && s.tmux_session.is_some())
        .collect();
    let active_ids: HashSet<String> = live_manual.iter().map(|s| s.id.clone()).collect();
    lock(state)?.prune_manual_fingerprints(&active_ids);

    let excluded: HashSet<String> = ctx.settings.excluded_project_ids()?.into_iter().collect();
    let mut open_input_tasks: HashSet<String> = ctx
        .inputs
        .list_input_requests()?
        .into_iter()
        .filter(InputRequest::is_open)
        .map(|r| r.task_id)
        .collect();

    let now = ctx.clock.now_unix();
    let mut actions = Vec::new();

    for session in live_manual {
        if excluded.contains(&session.project_id) {
            continue;
        }
        let Some(tmux) = session.tmux_session.clone() else {
            continue;
        };
        let Some(mut task) = ctx.session.tasks.find_by_id(&session.task_id)? else {
            continue;
        };
        if task.is_done() {
            continue;
        }

        let (assessment, fingerprint) = inspect_manual_pane(ctx.manual, &tmux);
        if fingerprint.is_empty() {
            continue;
        }

        if assessment.activity == ManualSessionActivity::Working {
            if open_input_tasks.remove(&session.task_id) {
                let _ = resolve_open_input_requests_for_task(
                    ctx.inputs,
                    task.id(),
                    "Manual session resumed working.",
                    now,
                );
                task.unblock();
                let _ = task.move_to(KanbanStatus::InProgress, &HashSet::new());
                ctx.session.tasks.save(&task)?;
                lock(state)?.clear_manual_fingerprint(&session.id);
                audit(
                    ctx.session.logs,
                    &GodModeAuditEvent {
                        session_id: Some(session.id.clone()),
                        outcome: Some("ResumedWorking".to_string()),
                        ..GodModeAuditEvent::for_task(
                            AuditEventKind::Answered,
                            task.id(),
                            task.project_id(),
                            "Manual session resumed working; cleared pending blocker.",
                            now,
                        )
                    },
                )?;
                actions.push(ManualSupervisionAction::ResumedWorking {
                    session_id: session.id.clone(),
                    task_id: task.id().to_string(),
                });
            }
            continue;
        }

        if open_input_tasks.contains(&session.task_id)
            || lock(state)?.is_manual_fingerprint_seen(&session.id, &fingerprint)
        {
            continue;
        }

        match assessment.activity {
            ManualSessionActivity::Working => {}
            ManualSessionActivity::WaitingForInput => {
                lock(state)?.record_manual_fingerprint(&session.id, &fingerprint);
                let question = assessment
                    .waiting_reason
                    .unwrap_or_else(|| assessment.summary.clone());
                let action = escalate_manual_session(
                    ctx,
                    &session,
                    &task,
                    NeedsInputKind::DecisionRequired,
                    "Manual session is waiting for your input.",
                    &question,
                )?;
                open_input_tasks.insert(session.task_id.clone());
                actions.push(action);
            }
            ManualSessionActivity::IdleAtPrompt => {
                if !assessment.has_agent_output {
                    continue;
                }
                if assessment.needs_human_decision {
                    lock(state)?.record_manual_fingerprint(&session.id, &fingerprint);
                    let question = assessment
                        .waiting_reason
                        .unwrap_or_else(|| assessment.summary.clone());
                    let action = escalate_manual_session(
                        ctx,
                        &session,
                        &task,
                        NeedsInputKind::DecisionRequired,
                        "Manual session is idle and asking for your decision.",
                        &question,
                    )?;
                    open_input_tasks.insert(session.task_id.clone());
                    actions.push(action);
                    continue;
                }
                if now.saturating_sub(session.started_at_unix) < MANUAL_SUPERVISION_GRACE_SECS {
                    continue;
                }

                lock(state)?.record_manual_fingerprint(&session.id, &fingerprint);
                let verification = verify_session(
                    ctx.session.projects,
                    ctx.session.tasks,
                    ctx.session.sessions,
                    ctx.session.memory,
                    ctx.gate_runner,
                    &session.id,
                    CompletionRule::RequireVerifiedGate,
                )?;
                let failure = (!verification.task_closed && !verification.needs_human_review)
                    .then(|| verification.evaluation.tail_output.clone());
                let _ = record_session_telemetry(
                    ctx.telemetry,
                    &session,
                    task.complexity(),
                    verification.evaluation.verdict,
                    failure,
                );

                if verification.task_closed {
                    let _ = ctx.manual.close_session(&tmux);
                    if let Some(worktrees) = ctx.session.worktrees {
                        let _ = release_session_worktree(
                            ctx.session.projects,
                            worktrees,
                            &session,
                            true,
                        );
                    }
                    let _ = resolve_open_input_requests_for_task(
                        ctx.inputs,
                        task.id(),
                        "Closed automatically on green .gate.",
                        now,
                    );
                    lock(state)?.clear_manual_fingerprint(&session.id);
                    let _ = ctx.notifier.notify(
                        "Kleiber God Mode: task completed",
                        &format!(
                            "{}: verification gate passed; manual session closed.",
                            task.title()
                        ),
                        "default",
                    );
                    audit(
                        ctx.session.logs,
                        &GodModeAuditEvent {
                            session_id: Some(session.id.clone()),
                            provider_id: Some(session.provider_id.clone()),
                            model: Some(session.model.clone()),
                            outcome: Some("Done".to_string()),
                            ..GodModeAuditEvent::for_task(
                                AuditEventKind::Outcome,
                                task.id(),
                                task.project_id(),
                                "Manual session idle with green .gate; task closed.",
                                now,
                            )
                        },
                    )?;
                    actions.push(ManualSupervisionAction::ClosedDone {
                        session_id: session.id.clone(),
                        task_id: task.id().to_string(),
                    });
                } else if verification.needs_human_review {
                    let question = format!(
                        "Last output: {}\n\nReply to continue in the live terminal, or mark the task Done.",
                        assessment.summary
                    );
                    let action = escalate_manual_session(
                        ctx,
                        &session,
                        &task,
                        NeedsInputKind::DecisionRequired,
                        "Manual session is idle with no automatic .gate.",
                        &question,
                    )?;
                    open_input_tasks.insert(session.task_id.clone());
                    actions.push(action);
                } else {
                    let (clean_tail, _) = strip_ansi_and_osc(&verification.evaluation.tail_output);
                    let question = format!(
                        "Verification gate failed:\n{}\n\nReply to send instructions to the live terminal, or open it to fix.",
                        clean_tail.trim()
                    );
                    let action = escalate_manual_session(
                        ctx,
                        &session,
                        &task,
                        NeedsInputKind::RetryCapReached,
                        "Manual session is idle, but .gate failed.",
                        &question,
                    )?;
                    open_input_tasks.insert(session.task_id.clone());
                    actions.push(action);
                }
            }
        }
    }

    Ok(actions)
}

fn session_output(ctx: &GodModeContext<'_>, session: &SessionRecord) -> String {
    let mut output: String = ctx
        .session
        .logs
        .read_recent(&session.id, 400)
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e.stream == "agent")
        .map(|e| e.message + "\n")
        .collect();
    output.push_str(&session.output_summary);
    output
}

fn mark_session_stopped(ctx: &GodModeContext<'_>, session_id: &str) -> Result<(), String> {
    let Some(mut session) = ctx.session.sessions.find_by_id(session_id)? else {
        return Ok(());
    };
    session.status = SessionStatus::Failed;
    session.finished_at_unix = Some(ctx.clock.now_unix());
    session.output_summary = "Stopped by the God Mode kill switch.".to_string();
    ctx.session.sessions.save(&session)?;
    requeue_task(ctx.session.tasks, &session.task_id)
}

/// Puts an interrupted task back in the ready queue so it is never shown as running.
fn requeue_task(tasks: &dyn TaskRepository, task_id: &str) -> Result<(), String> {
    let Some(mut task) = tasks.find_by_id(task_id)? else {
        return Ok(());
    };
    if matches!(
        task.status(),
        KanbanStatus::InProgress | KanbanStatus::Verification
    ) {
        task.move_to(KanbanStatus::Todo, &HashSet::new())
            .map_err(|e| e.to_string())?;
        tasks.save(&task)?;
    }
    Ok(())
}

fn is_cancelled(state: &Mutex<GodModeState>, task_id: &str) -> Result<bool, String> {
    Ok(lock(state)?.is_cancelled(task_id))
}

struct RunProgress {
    attempts: u8,
    session_ids: Vec<String>,
    last_session: Option<SessionRecord>,
}

impl RunProgress {
    fn report(
        &self,
        task_id: &str,
        outcome: GodModeTaskOutcome,
        detail: String,
        worktree: Option<WorktreeRelease>,
    ) -> GodModeTaskReport {
        GodModeTaskReport {
            task_id: task_id.to_string(),
            outcome,
            attempts: self.attempts,
            session_ids: self.session_ids.clone(),
            detail,
            worktree,
        }
    }
}

/// Runs one dispatched task unattended until Done, human review, a human question, or the kill
/// switch. Always releases the task's scheduler slot and audits the outcome.
pub fn run_god_mode_task(
    ctx: &GodModeContext<'_>,
    state: &Mutex<GodModeState>,
    launch: &LaunchDecision,
) -> Result<GodModeTaskReport, String> {
    let result = run_task_attempts(ctx, state, launch);
    lock(state)?.finish(&launch.task_id);

    let (outcome, reason) = match &result {
        Ok(report) => (format!("{:?}", report.outcome), report.detail.clone()),
        Err(err) => ("Error".to_string(), err.clone()),
    };
    let event = GodModeAuditEvent {
        outcome: Some(outcome),
        session_id: result
            .as_ref()
            .ok()
            .and_then(|r| r.session_ids.last().cloned()),
        ..GodModeAuditEvent::for_task(
            AuditEventKind::Outcome,
            &launch.task_id,
            &launch.project_id,
            &reason,
            ctx.clock.now_unix(),
        )
    };
    audit(ctx.session.logs, &event)?;
    result
}

fn run_task_attempts(
    ctx: &GodModeContext<'_>,
    state: &Mutex<GodModeState>,
    launch: &LaunchDecision,
) -> Result<GodModeTaskReport, String> {
    let task = ctx
        .session
        .tasks
        .find_by_id(&launch.task_id)?
        .ok_or_else(|| format!("task '{}' does not exist", launch.task_id))?;
    let project = ctx
        .session
        .projects
        .find_by_id(task.project_id())?
        .ok_or_else(|| format!("project '{}' does not exist", task.project_id()))?;

    let mut provider_id = launch.recommendation.provider_id.clone();
    let mut tried_providers: HashSet<String> = HashSet::new();
    let mut progress = RunProgress {
        attempts: 0,
        session_ids: Vec::new(),
        last_session: None,
    };
    let mut gate_attempt: u8 = 1;

    loop {
        if is_cancelled(state, task.id())? {
            return Ok(progress.report(
                task.id(),
                GodModeTaskOutcome::Cancelled,
                "Stopped by the God Mode kill switch.".to_string(),
                None,
            ));
        }
        progress.attempts += 1;

        let signal = attempt_once(ctx, state, &task, &provider_id, &mut progress)?;
        let Some(signal) = signal else {
            return Ok(progress.report(
                task.id(),
                GodModeTaskOutcome::Cancelled,
                "Stopped by the God Mode kill switch.".to_string(),
                None,
            ));
        };

        match GodModeOutcomePolicy::after_attempt(project.kind(), gate_attempt, &signal) {
            AttemptDecision::MarkDone => {
                let worktree = release_worktree(ctx, &progress, true)?;
                return Ok(progress.report(
                    task.id(),
                    GodModeTaskOutcome::Done,
                    "Verification gate passed; task closed.".to_string(),
                    worktree,
                ));
            }
            AttemptDecision::HumanReview { reason } => {
                let _ = ctx.notifier.notify(
                    "Kleiber God Mode: ready for review",
                    &format!("{}: {reason}", task.title()),
                    "default",
                );
                let worktree = release_worktree(ctx, &progress, false)?;
                return Ok(progress.report(
                    task.id(),
                    GodModeTaskOutcome::HumanReview,
                    reason,
                    worktree,
                ));
            }
            AttemptDecision::Retry => {
                gate_attempt += 1;
            }
            AttemptDecision::SwitchProvider => {
                tried_providers.insert(provider_id.clone());
                if signal == AttemptSignal::RateLimited {
                    set_provider_quota(ctx.quotas, ctx.session.providers, &provider_id, 0, None)?;
                }
                let pool: Vec<ProviderProfile> = launchable_live_profiles(ctx)?
                    .into_iter()
                    .filter(|p| !tried_providers.contains(&p.id))
                    .collect();
                match RoutingPolicy::recommend(task.complexity(), &pool) {
                    Ok(next) => {
                        lock(state)?.reroute(task.id(), &next);
                        audit(
                            ctx.session.logs,
                            &GodModeAuditEvent {
                                provider_id: Some(next.provider_id.clone()),
                                model: Some(next.model.clone()),
                                ..GodModeAuditEvent::for_task(
                                    AuditEventKind::Decision,
                                    task.id(),
                                    task.project_id(),
                                    &format!(
                                        "No quota left on '{provider_id}'; failing over to {} ({}).",
                                        next.provider_name, next.model
                                    ),
                                    ctx.clock.now_unix(),
                                )
                            },
                        )?;
                        provider_id = next.provider_id;
                    }
                    Err(_) => {
                        return escalate(
                            ctx,
                            &task,
                            &progress,
                            NeedsInputKind::ProvidersExhausted,
                            "Every provider hit its usage limit on this task.",
                            "All providers are out of quota. God Mode paused new launches until quota returns. Re-queue this task as is, or add instructions for the next attempt.",
                        );
                    }
                }
            }
            AttemptDecision::Escalate {
                kind,
                reason,
                question,
            } => return escalate(ctx, &task, &progress, kind, &reason, &question),
        }
    }
}

/// Launches one Orchestrator session and classifies what happened.
/// Returns `None` when the kill switch fired while the session was running.
fn attempt_once(
    ctx: &GodModeContext<'_>,
    state: &Mutex<GodModeState>,
    task: &Task,
    provider_id: &str,
    progress: &mut RunProgress,
) -> Result<Option<AttemptSignal>, String> {
    let answers = render_operator_answers(
        &ctx.inputs
            .list_input_requests()?
            .into_iter()
            .filter(|r| r.task_id == task.id())
            .collect::<Vec<_>>(),
    );
    let mut note = unattended_brief_note();
    if let Some(answers) = answers {
        note.push('\n');
        note.push_str(&answers);
    }

    let profiles = live_profiles(ctx)?;
    let live_ctx = SessionUseCaseContext {
        providers: &profiles,
        ..ctx.session
    };
    let launched = launch_task_session(
        &live_ctx,
        &LaunchTaskInput {
            task_id: task.id().to_string(),
            mode: ExecutionMode::Orchestrator,
            required_capabilities: vec![],
            provider_override: Some(provider_id.to_string()),
            initial_message: Some(note),
            resume: false,
        },
    );

    let session = match launched {
        Err(error) => {
            if is_cancelled(state, task.id())? {
                return Ok(None);
            }
            return Ok(Some(
                if error == RoutingError::NoQuotaAvailable.to_string() {
                    AttemptSignal::NoQuota
                } else {
                    AttemptSignal::LaunchFailed { error }
                },
            ));
        }
        Ok(session) => session,
    };

    progress.session_ids.push(session.id.clone());
    progress.last_session = Some(session.clone());
    lock(state)?.attach_session(task.id(), &session.id);
    record_launch_quota(
        ctx.quotas,
        ctx.session.providers,
        &session.provider_id,
        task.complexity(),
        session.status == SessionStatus::RateLimited,
    )?;
    audit(
        ctx.session.logs,
        &GodModeAuditEvent {
            session_id: Some(session.id.clone()),
            provider_id: Some(session.provider_id.clone()),
            model: Some(session.model.clone()),
            outcome: Some(format!("{:?}", session.status)),
            ..GodModeAuditEvent::for_task(
                AuditEventKind::Attempt,
                task.id(),
                task.project_id(),
                &format!("Attempt {} finished.", progress.attempts),
                ctx.clock.now_unix(),
            )
        },
    )?;

    if is_cancelled(state, task.id())? {
        mark_session_stopped(ctx, &session.id)?;
        return Ok(None);
    }
    if session.status == SessionStatus::RateLimited {
        return Ok(Some(AttemptSignal::RateLimited));
    }
    if let Some((kind, question)) = detect_needs_input(&session_output(ctx, &session)) {
        return Ok(Some(AttemptSignal::NeedsInput { kind, question }));
    }

    let verification = verify_session(
        ctx.session.projects,
        ctx.session.tasks,
        ctx.session.sessions,
        ctx.session.memory,
        ctx.gate_runner,
        &session.id,
        CompletionRule::RequireVerifiedGate,
    )?;
    let failure = (!verification.task_closed && !verification.needs_human_review)
        .then(|| verification.evaluation.tail_output.clone());
    record_session_telemetry(
        ctx.telemetry,
        &session,
        task.complexity(),
        verification.evaluation.verdict,
        failure,
    )?;
    Ok(Some(AttemptSignal::Gate {
        verdict: verification.evaluation.verdict,
        tail_output: verification.evaluation.tail_output,
    }))
}

fn release_worktree(
    ctx: &GodModeContext<'_>,
    progress: &RunProgress,
    task_closed: bool,
) -> Result<Option<WorktreeRelease>, String> {
    match (&progress.last_session, ctx.session.worktrees) {
        (Some(session), Some(worktrees)) => {
            release_session_worktree(ctx.session.projects, worktrees, session, task_closed)
        }
        _ => Ok(None),
    }
}

/// Moves the task to "Needs input", stores the question, and notifies the user (macOS + ntfy).
fn escalate(
    ctx: &GodModeContext<'_>,
    task: &Task,
    progress: &RunProgress,
    kind: NeedsInputKind,
    reason: &str,
    question: &str,
) -> Result<GodModeTaskReport, String> {
    let now = ctx.clock.now_unix();
    let request = InputRequest::open(task.id(), task.project_id(), kind, reason, question, now)
        .map_err(|e| e.to_string())?;
    ctx.inputs.save_input_request(&request)?;
    block_task(ctx.session.tasks, task.id(), &request.blocker_text())?;
    let _ = ctx.notifier.notify(
        &format!("Kleiber God Mode: {}", kind.label()),
        &format!("{}: {}", task.title(), request.question),
        "high",
    );
    audit(
        ctx.session.logs,
        &GodModeAuditEvent {
            outcome: Some(request.id.clone()),
            ..GodModeAuditEvent::for_task(
                AuditEventKind::Escalated,
                task.id(),
                task.project_id(),
                reason,
                now,
            )
        },
    )?;
    let worktree = release_worktree(ctx, progress, false)?;
    Ok(progress.report(
        task.id(),
        GodModeTaskOutcome::NeedsInput,
        format!("{reason} {}", request.question),
        worktree,
    ))
}

/// Kill switch: turns God Mode off and terminates God Mode sessions; manual sessions are
/// never touched.
pub fn stop_all_god_mode(
    ctx: &GodModeContext<'_>,
    state: &Mutex<GodModeState>,
) -> Result<StopAllReport, String> {
    let stopped = lock(state)?.stop_all();
    let task_ids: HashSet<&str> = stopped.iter().map(|t| t.task_id.as_str()).collect();
    let mut terminated = Vec::new();
    for session in ctx.session.sessions.list(None)? {
        let is_god_mode = task_ids.contains(session.task_id.as_str())
            && session.mode == ExecutionMode::Orchestrator;
        if session.status != SessionStatus::Running || !is_god_mode {
            continue;
        }
        let _ = ctx.terminator.terminate(&session.id);
        mark_session_stopped(ctx, &session.id)?;
        terminated.push(session.id);
    }
    let report = StopAllReport {
        stopped_tasks: stopped.into_iter().map(|t| t.task_id).collect(),
        terminated_sessions: terminated,
    };
    audit(
        ctx.session.logs,
        &GodModeAuditEvent {
            outcome: Some(format!(
                "{} task(s), {} session(s) terminated",
                report.stopped_tasks.len(),
                report.terminated_sessions.len()
            )),
            ..GodModeAuditEvent::global(
                AuditEventKind::StopAll,
                "Kill switch: God Mode off and its sessions terminated.",
                ctx.clock.now_unix(),
            )
        },
    )?;
    Ok(report)
}

/// Records the human's answer and re-queues the task; the answer is injected into the
/// context pack of its next God Mode session.
pub fn answer_input_request(
    inputs: &dyn InputRequestRepository,
    tasks: &dyn TaskRepository,
    logs: &dyn SessionLogStore,
    clock: &dyn Clock,
    request_id: &str,
    answer: &str,
) -> Result<InputRequest, String> {
    let mut request = inputs
        .find_input_request(request_id)?
        .ok_or_else(|| format!("input request '{request_id}' does not exist"))?;
    let now = clock.now_unix();
    request.answer(answer, now).map_err(|e| e.to_string())?;
    inputs.save_input_request(&request)?;

    if let Some(mut task) = tasks.find_by_id(&request.task_id)? {
        task.unblock();
        tasks.save(&task)?;
    }
    audit(
        logs,
        &GodModeAuditEvent::for_task(
            AuditEventKind::Answered,
            &request.task_id,
            &request.project_id,
            "Operator answered; task re-queued with the answer in its context pack.",
            now,
        ),
    )?;
    Ok(request)
}

/// Records the human's answer: if the task has a live manual `tmux` session, forwards the answer
/// directly into that terminal and clears its supervision fingerprint; otherwise re-queues the
/// task for its next autonomous God Mode session.
pub fn answer_input_request_with_dispatch(
    ctx: &GodModeContext<'_>,
    state: &Mutex<GodModeState>,
    request_id: &str,
    answer: &str,
) -> Result<InputRequest, String> {
    let mut request = ctx
        .inputs
        .find_input_request(request_id)?
        .ok_or_else(|| format!("input request '{request_id}' does not exist"))?;
    let now = ctx.clock.now_unix();
    request.answer(answer, now).map_err(|e| e.to_string())?;

    let live_manual = ctx
        .session
        .sessions
        .list(Some(&request.project_id))?
        .into_iter()
        .find(|s| {
            s.task_id == request.task_id
                && s.status == SessionStatus::Running
                && s.tmux_session.is_some()
        });

    if let Some(session) = live_manual {
        let tmux = session.tmux_session.as_deref().unwrap_or_default();
        ctx.manual.send_input(tmux, answer.trim())?;
        ctx.inputs.save_input_request(&request)?;
        lock(state)?.clear_manual_fingerprint(&session.id);
        if let Some(mut task) = ctx.session.tasks.find_by_id(&request.task_id)? {
            task.unblock();
            let _ = task.move_to(KanbanStatus::InProgress, &HashSet::new());
            ctx.session.tasks.save(&task)?;
        }
        audit(
            ctx.session.logs,
            &GodModeAuditEvent {
                session_id: Some(session.id),
                ..GodModeAuditEvent::for_task(
                    AuditEventKind::Answered,
                    &request.task_id,
                    &request.project_id,
                    "Operator answered; sent directly into live manual session.",
                    now,
                )
            },
        )?;
        return Ok(request);
    }

    ctx.inputs.save_input_request(&request)?;
    if let Some(mut task) = ctx.session.tasks.find_by_id(&request.task_id)? {
        task.unblock();
        ctx.session.tasks.save(&task)?;
    }
    audit(
        ctx.session.logs,
        &GodModeAuditEvent::for_task(
            AuditEventKind::Answered,
            &request.task_id,
            &request.project_id,
            "Operator answered; task re-queued with the answer in its context pack.",
            now,
        ),
    )?;
    Ok(request)
}

/// Closes every open `InputRequest` belonging to `task_id` (used when the task is marked Done).
pub fn resolve_open_input_requests_for_task(
    inputs: &dyn InputRequestRepository,
    task_id: &str,
    resolution_note: &str,
    now_unix: u64,
) -> Result<usize, String> {
    let mut resolved = 0;
    for mut request in inputs.list_input_requests()? {
        if request.task_id == task_id && request.is_open() {
            request
                .answer(resolution_note, now_unix)
                .map_err(|e| e.to_string())?;
            inputs.save_input_request(&request)?;
            resolved += 1;
        }
    }
    Ok(resolved)
}

/// Suspends a live manual (`Conductor`) session cleanly from God Mode: detaches & terminates its
/// `tmux` session and marks the session `Completed`, while keeping the task open so `Resume`
/// continues the conversation later.
pub fn suspend_manual_session(
    ctx: &GodModeContext<'_>,
    state: &Mutex<GodModeState>,
    session_id: &str,
) -> Result<SessionRecord, String> {
    let mut session = ctx
        .session
        .sessions
        .find_by_id(session_id)?
        .ok_or_else(|| format!("session '{session_id}' does not exist"))?;
    if session.status != SessionStatus::Running {
        return Err(format!("session '{session_id}' is not running"));
    }
    let tmux = session
        .tmux_session
        .clone()
        .ok_or_else(|| format!("session '{session_id}' is not a manual terminal session"))?;

    let _ = ctx.manual.close_session(&tmux);
    let now = ctx.clock.now_unix();
    session.status = SessionStatus::Completed;
    session.finished_at_unix = Some(now);
    session.output_summary = "Suspended from God Mode; click Resume to continue.".to_string();
    ctx.session.sessions.save(&session)?;
    lock(state)?.clear_manual_fingerprint(&session.id);

    audit(
        ctx.session.logs,
        &GodModeAuditEvent {
            session_id: Some(session.id.clone()),
            outcome: Some("Suspended".to_string()),
            ..GodModeAuditEvent::for_task(
                AuditEventKind::Outcome,
                &session.task_id,
                &session.project_id,
                "Manual session suspended from God Mode; task stays open for Resume.",
                now,
            )
        },
    )?;
    Ok(session)
}

/// Startup reconciliation: an autonomous (non-tmux) session can never survive an app restart,
/// so any still marked Running is closed and its task returns to the ready queue.
pub fn reconcile_interrupted_sessions(
    sessions: &dyn SessionRepository,
    tasks: &dyn TaskRepository,
    logs: &dyn SessionLogStore,
    clock: &dyn Clock,
) -> Result<Vec<String>, String> {
    let now = clock.now_unix();
    let mut interrupted = Vec::new();
    for mut session in sessions.list(None)? {
        if session.status != SessionStatus::Running || session.tmux_session.is_some() {
            continue;
        }
        session.status = SessionStatus::Failed;
        session.finished_at_unix = Some(now);
        session.output_summary =
            "Interrupted: Kleiber restarted while this autonomous session was running.".to_string();
        sessions.save(&session)?;
        requeue_task(tasks, &session.task_id)?;
        audit(
            logs,
            &GodModeAuditEvent {
                session_id: Some(session.id.clone()),
                ..GodModeAuditEvent::for_task(
                    AuditEventKind::Interrupted,
                    &session.task_id,
                    &session.project_id,
                    "Autonomous session interrupted by an app restart; task re-queued.",
                    now,
                )
            },
        )?;
        interrupted.push(session.id);
    }
    Ok(interrupted)
}

/// Opts a project in or out of God Mode. Excluding stops new launches; a running session
/// finishes normally.
pub fn set_project_god_mode_excluded(
    ctx: &GodModeContext<'_>,
    project_id: &str,
    excluded: bool,
) -> Result<Vec<String>, String> {
    ctx.session
        .projects
        .find_by_id(project_id)?
        .ok_or_else(|| format!("project '{project_id}' does not exist"))?;
    ctx.settings.set_project_excluded(project_id, excluded)?;
    ctx.settings.excluded_project_ids()
}

fn truncate_activity(text: &str, max_chars: usize) -> String {
    let compact: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = String::new();
    for (i, ch) in compact.chars().enumerate() {
        if i >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

fn summarize_log_message(stream: &str, raw: &str) -> Option<String> {
    let (clean, _) = strip_ansi_and_osc(raw);
    let trimmed = clean.trim();
    if trimmed.is_empty() {
        return None;
    }
    if stream == "agent" && trimmed.starts_with('{') {
        if let Ok(val) = serde_json::from_str::<serde_json::Value>(trimmed) {
            let kind = val.get("type").and_then(|v| v.as_str()).unwrap_or("");
            if kind == "item.completed" {
                if let Some(item) = val.get("item") {
                    let item_type = item.get("type").and_then(|v| v.as_str()).unwrap_or("");
                    if let Some(text) = item
                        .get("text")
                        .and_then(|v| v.as_str())
                        .filter(|_| matches!(item_type, "agent_message" | "message"))
                    {
                        return Some(truncate_activity(text, 120));
                    }
                    if matches!(item_type, "command_execution" | "tool_call") {
                        if let Some(cmd) = item
                            .get("command")
                            .or_else(|| item.get("tool"))
                            .and_then(|v| v.as_str())
                        {
                            return Some(truncate_activity(&format!("Ran {cmd}"), 120));
                        }
                    }
                }
                return None;
            }
            if kind == "assistant" {
                if let Some(blocks) = val
                    .get("message")
                    .and_then(|m| m.get("content"))
                    .and_then(|c| c.as_array())
                {
                    for block in blocks.iter().rev() {
                        if let Some(text) = block.get("text").and_then(|v| v.as_str()) {
                            return Some(truncate_activity(text, 120));
                        }
                        if let Some(name) = block.get("name").and_then(|v| v.as_str()) {
                            return Some(truncate_activity(&format!("Tool {name}"), 120));
                        }
                    }
                }
                return None;
            }
            if kind == "result" {
                return val
                    .get("result")
                    .and_then(|v| v.as_str())
                    .map(|s| truncate_activity(s, 120));
            }
            return None;
        }
    }
    Some(truncate_activity(trimmed, 120))
}

fn latest_session_activity(logs: &dyn SessionLogStore, session_id: &str) -> Option<String> {
    let entries = logs.read_recent(session_id, 25).ok()?;
    entries
        .iter()
        .rev()
        .find_map(|entry| summarize_log_message(&entry.stream, &entry.message))
}

/// Builds the God Mode view: running (with log links), manual sessions, queued and waiting tasks.
pub fn god_mode_overview(
    ctx: &GodModeContext<'_>,
    state: &Mutex<GodModeState>,
) -> Result<GodModeOverview, String> {
    let snapshot = lock(state)?.snapshot();
    let in_flight: HashSet<&str> = snapshot
        .in_flight
        .iter()
        .map(|t| t.task_id.as_str())
        .collect();

    let all_tasks: std::collections::HashMap<String, String> = ctx
        .session
        .tasks
        .list_all()?
        .into_iter()
        .map(|t| (t.id().to_string(), t.title().to_string()))
        .collect();

    let mut manual_sessions = Vec::new();
    let mut manual_task_ids: HashSet<String> = HashSet::new();
    for session in ctx.session.sessions.list(None)? {
        if session.status != SessionStatus::Running {
            continue;
        }
        let Some(tmux) = session.tmux_session.clone() else {
            continue;
        };
        let (assessment, _) = inspect_manual_pane(ctx.manual, &tmux);
        let occupies_slot = assessment.activity.occupies_concurrency_slot();
        let task_title = all_tasks
            .get(&session.task_id)
            .cloned()
            .unwrap_or_else(|| session.task_id.clone());
        manual_task_ids.insert(session.task_id.clone());
        manual_sessions.push(ManualSessionRow {
            session_id: session.id,
            task_id: session.task_id,
            task_title,
            project_id: session.project_id,
            provider_name: session.provider_name,
            model: session.model,
            tmux_session: tmux,
            activity: assessment.activity,
            occupies_slot,
            summary: assessment.summary,
            started_at_unix: session.started_at_unix,
        });
    }
    manual_sessions.sort_by_key(|m| m.started_at_unix);
    let manual_active_count = manual_sessions.iter().filter(|m| m.occupies_slot).count();

    let mut queued: Vec<GodModeCandidate> = eligible_candidates(ctx)?
        .into_iter()
        .filter(|c| !in_flight.contains(c.task_id.as_str()))
        .filter(|c| !manual_task_ids.contains(&c.task_id))
        .collect();
    queued.sort_by_key(|c| (c.priority, c.age_rank));

    let running = snapshot
        .in_flight
        .iter()
        .map(|task| GodModeRunningRow {
            log_path: task
                .session_id
                .as_deref()
                .map(|id| ctx.session.logs.log_path_for(id)),
            last_activity: task
                .session_id
                .as_deref()
                .and_then(|id| latest_session_activity(ctx.session.logs, id)),
            task: task.clone(),
        })
        .collect();
    let mut waiting: Vec<InputRequest> = ctx
        .inputs
        .list_input_requests()?
        .into_iter()
        .filter(InputRequest::is_open)
        .collect();
    waiting.sort_by_key(|r| r.created_at_unix);

    Ok(GodModeOverview {
        snapshot,
        running,
        manual_sessions,
        manual_active_count,
        queued,
        waiting,
        excluded_project_ids: ctx.settings.excluded_project_ids()?,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, VecDeque};
    use std::sync::Arc;

    use super::*;
    use crate::application::ports::{
        AgentCommandSpec, AgentRunner, MemoryStore, ProjectRepository, RunnerResolver,
        SessionOutcome, SessionRequest,
    };
    use crate::domain::gate::{GateEvaluation, GateVerdict};
    use crate::domain::god_mode::{DeterministicDecisionEngine, GodModeStatus, IdleReason};
    use crate::domain::mcp::ZeroBloatMcpSelector;
    use crate::domain::project::{Project, ProjectKind, ProjectPhase};
    use crate::domain::quota::QuotaState;
    use crate::domain::routing::{ModelEffort, ProviderKind, TaskComplexity};
    use crate::domain::task::{NewTaskInput, TaskPriority};
    use crate::domain::telemetry::{ImprovementProposal, TelemetryRecord};

    // ---- fakes -------------------------------------------------------------------------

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

    /// Keeps insertion order on update, like SQLite's rowid-ordered UPSERT.
    #[derive(Default)]
    struct FakeTasks(Mutex<Vec<Task>>);
    impl FakeTasks {
        fn status(&self, id: &str) -> KanbanStatus {
            self.find_by_id(id).unwrap().unwrap().status()
        }
    }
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
            let mut guard = self.0.lock().unwrap();
            match guard.iter_mut().find(|t| t.id() == task.id()) {
                Some(slot) => *slot = task.clone(),
                None => guard.push(task.clone()),
            }
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakeSessions(Mutex<Vec<SessionRecord>>);
    impl SessionRepository for FakeSessions {
        fn list(&self, project_id: Option<&str>) -> Result<Vec<SessionRecord>, String> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|s| project_id.is_none_or(|p| s.project_id == p))
                .cloned()
                .collect())
        }
        fn find_by_id(&self, id: &str) -> Result<Option<SessionRecord>, String> {
            Ok(self.0.lock().unwrap().iter().find(|s| s.id == id).cloned())
        }
        fn save(&self, record: &SessionRecord) -> Result<(), String> {
            let mut guard = self.0.lock().unwrap();
            guard.retain(|s| s.id != record.id);
            guard.push(record.clone());
            Ok(())
        }
    }

    struct FakeMemory;
    impl MemoryStore for FakeMemory {
        fn read_memory(&self, _: &str) -> Result<Option<String>, String> {
            Ok(Some("# MEMORY.md\n".into()))
        }
        fn save_memory(&self, _: &str, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn save_kanban_md(&self, _: &str, _: &str) -> Result<String, String> {
            Ok("kanban.md".into())
        }
    }

    #[derive(Default)]
    struct FakeLogs(Mutex<HashMap<String, Vec<SessionLogEntry>>>);
    impl FakeLogs {
        fn audit_kinds(&self) -> Vec<String> {
            self.0
                .lock()
                .unwrap()
                .get(GOD_MODE_AUDIT_LOG_ID)
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .map(|e| {
                    let event: GodModeAuditEvent = serde_json::from_str(&e.message).unwrap();
                    format!("{:?}", event.kind)
                })
                .collect()
        }
    }
    impl SessionLogStore for FakeLogs {
        fn log_path_for(&self, id: &str) -> String {
            format!("~/.kleiber/logs/{id}.jsonl")
        }
        fn append(&self, id: &str, entry: &SessionLogEntry) -> Result<(), String> {
            self.0
                .lock()
                .unwrap()
                .entry(id.to_string())
                .or_default()
                .push(entry.clone());
            Ok(())
        }
        fn read_recent(&self, id: &str, max: usize) -> Result<Vec<SessionLogEntry>, String> {
            let list = self.0.lock().unwrap().get(id).cloned().unwrap_or_default();
            let skip = list.len().saturating_sub(max);
            Ok(list.into_iter().skip(skip).collect())
        }
    }

    #[derive(Default)]
    struct FakeQuota(Mutex<HashMap<String, QuotaState>>);
    impl QuotaRepository for FakeQuota {
        fn list(&self) -> Result<Vec<QuotaState>, String> {
            Ok(self.0.lock().unwrap().values().cloned().collect())
        }
        fn find_by_provider(&self, id: &str) -> Result<Option<QuotaState>, String> {
            Ok(self.0.lock().unwrap().get(id).cloned())
        }
        fn save(&self, state: &QuotaState) -> Result<(), String> {
            self.0
                .lock()
                .unwrap()
                .insert(state.provider_id.clone(), state.clone());
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakeTelemetry(Mutex<Vec<TelemetryRecord>>);
    impl TelemetryRepository for FakeTelemetry {
        fn list_telemetry(&self) -> Result<Vec<TelemetryRecord>, String> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn save_telemetry(&self, r: &TelemetryRecord) -> Result<(), String> {
            self.0.lock().unwrap().push(r.clone());
            Ok(())
        }
        fn list_proposals(&self) -> Result<Vec<ImprovementProposal>, String> {
            Ok(vec![])
        }
        fn find_proposal_by_id(&self, _: &str) -> Result<Option<ImprovementProposal>, String> {
            Ok(None)
        }
        fn save_proposal(&self, _: &ImprovementProposal) -> Result<(), String> {
            Ok(())
        }
    }

    /// Scripted gate verdicts (`None` = no gate configured); the last one repeats.
    struct FakeGate(Mutex<VecDeque<Option<GateVerdict>>>);
    impl FakeGate {
        fn scripted(verdicts: Vec<Option<GateVerdict>>) -> Self {
            Self(Mutex::new(verdicts.into()))
        }
        fn current(&self) -> Option<GateVerdict> {
            let mut q = self.0.lock().unwrap();
            if q.len() > 1 {
                q.pop_front().unwrap()
            } else {
                *q.front().unwrap()
            }
        }
    }
    impl GateRunner for FakeGate {
        fn detect_gate_command(&self, _: &str) -> Option<String> {
            let q = self.0.lock().unwrap();
            q.front().copied().flatten().map(|_| "sh .gate".to_string())
        }
        fn run_gate(&self, _: &str, cmd: &str) -> Result<GateEvaluation, String> {
            let verdict = self.current().unwrap_or(GateVerdict::NotConfigured);
            Ok(GateEvaluation {
                verdict,
                command: Some(cmd.into()),
                exit_code: Some(i32::from(verdict != GateVerdict::Passed)),
                tail_output: if verdict == GateVerdict::Passed {
                    "GATE GREEN".into()
                } else {
                    "clippy: 3 warnings".into()
                },
            })
        }
    }

    #[derive(Default)]
    struct FakeNotifier(Mutex<Vec<(String, String, String)>>);
    impl Notifier for FakeNotifier {
        fn notify(&self, title: &str, message: &str, priority: &str) -> Result<bool, String> {
            self.0
                .lock()
                .unwrap()
                .push((title.into(), message.into(), priority.into()));
            Ok(true)
        }
    }

    #[derive(Default)]
    struct FakeSettings(Mutex<Vec<String>>);
    impl GodModeSettingsRepository for FakeSettings {
        fn excluded_project_ids(&self) -> Result<Vec<String>, String> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn set_project_excluded(&self, project_id: &str, excluded: bool) -> Result<(), String> {
            let mut guard = self.0.lock().unwrap();
            guard.retain(|p| p != project_id);
            if excluded {
                guard.push(project_id.to_string());
            }
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakeInputs(Mutex<Vec<InputRequest>>);
    impl InputRequestRepository for FakeInputs {
        fn list_input_requests(&self) -> Result<Vec<InputRequest>, String> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn find_input_request(&self, id: &str) -> Result<Option<InputRequest>, String> {
            Ok(self.0.lock().unwrap().iter().find(|r| r.id == id).cloned())
        }
        fn save_input_request(&self, request: &InputRequest) -> Result<(), String> {
            let mut guard = self.0.lock().unwrap();
            guard.retain(|r| r.id != request.id);
            guard.push(request.clone());
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakeTerminator(Mutex<Vec<String>>);
    impl SessionTerminator for FakeTerminator {
        fn terminate(&self, session_id: &str) -> Result<bool, String> {
            self.0.lock().unwrap().push(session_id.to_string());
            Ok(true)
        }
    }

    #[derive(Default)]
    struct FakeManualSessions {
        panes: Mutex<HashMap<String, Result<String, String>>>,
        sent: Mutex<Vec<(String, String)>>,
        closed: Mutex<Vec<String>>,
    }
    impl FakeManualSessions {
        fn set_pane(&self, tmux: &str, pane: &str) {
            self.panes
                .lock()
                .unwrap()
                .insert(tmux.to_string(), Ok(pane.to_string()));
        }
        fn set_capture_error(&self, tmux: &str, err: &str) {
            self.panes
                .lock()
                .unwrap()
                .insert(tmux.to_string(), Err(err.to_string()));
        }
    }
    impl ManualSessionController for FakeManualSessions {
        fn capture_pane(&self, tmux_session: &str) -> Result<String, String> {
            self.panes
                .lock()
                .unwrap()
                .get(tmux_session)
                .cloned()
                .unwrap_or_else(|| Ok(String::new()))
        }
        fn send_input(&self, tmux_session: &str, input: &str) -> Result<(), String> {
            self.sent
                .lock()
                .unwrap()
                .push((tmux_session.to_string(), input.to_string()));
            Ok(())
        }
        fn close_session(&self, tmux_session: &str) -> Result<(), String> {
            self.closed.lock().unwrap().push(tmux_session.to_string());
            Ok(())
        }
    }

    struct FakeClock(Mutex<u64>);
    impl Clock for FakeClock {
        fn now_unix(&self) -> u64 {
            let mut now = self.0.lock().unwrap();
            *now += 1;
            *now
        }
    }

    type Hook = Box<dyn Fn() + Send + Sync>;

    /// Scripted runner: pops outcomes (the last repeats) and records every request.
    struct FakeRunner {
        outcomes: Mutex<VecDeque<SessionOutcome>>,
        requests: Mutex<Vec<SessionRequest>>,
        on_launch: Mutex<Option<Hook>>,
    }
    impl FakeRunner {
        fn new(outcomes: Vec<SessionOutcome>) -> Self {
            Self {
                outcomes: Mutex::new(outcomes.into()),
                requests: Mutex::new(vec![]),
                on_launch: Mutex::new(None),
            }
        }
    }
    impl AgentRunner for FakeRunner {
        fn provider_kind(&self) -> ProviderKind {
            ProviderKind::ClaudeCli
        }
        fn build_command(&self, req: &SessionRequest) -> Result<AgentCommandSpec, String> {
            Ok(AgentCommandSpec {
                program: "agent".into(),
                args: vec![],
                env: vec![],
                working_dir: req.working_dir.clone(),
                command_preview: "agent".into(),
            })
        }
        fn launch_session(&self, req: &SessionRequest) -> Result<SessionOutcome, String> {
            self.requests.lock().unwrap().push(req.clone());
            if let Some(hook) = self.on_launch.lock().unwrap().as_ref() {
                hook();
            }
            let mut q = self.outcomes.lock().unwrap();
            let outcome = if q.len() > 1 {
                q.pop_front().unwrap()
            } else {
                q.front().cloned().unwrap()
            };
            Ok(outcome)
        }
    }
    struct FakeResolver(Arc<FakeRunner>);
    impl RunnerResolver for FakeResolver {
        fn resolve(&self, kind: &ProviderKind) -> Result<&dyn AgentRunner, String> {
            match kind {
                ProviderKind::ClaudeCli | ProviderKind::AgyCli | ProviderKind::CodexCli => {
                    Ok(self.0.as_ref())
                }
                other => Err(format!("no launch adapter for {other:?}")),
            }
        }
    }

    fn completed(lines: &[&str]) -> SessionOutcome {
        SessionOutcome {
            status: SessionStatus::Completed,
            exit_code: Some(0),
            tmux_session: None,
            output_summary: "Finished".into(),
            raw_lines: lines.iter().map(|l| l.to_string()).collect(),
        }
    }

    fn rate_limited() -> SessionOutcome {
        SessionOutcome {
            status: SessionStatus::Failed,
            exit_code: Some(1),
            tmux_session: None,
            output_summary: "usage limit reached".into(),
            raw_lines: vec!["You've hit your usage limit".into()],
        }
    }

    fn new_task(id: &str, project_id: &str, priority: TaskPriority) -> Task {
        Task::new(NewTaskInput {
            id: id.into(),
            project_id: project_id.into(),
            external_code: None,
            title: format!("Task {id}"),
            description: String::new(),
            status: KanbanStatus::Todo,
            priority,
            complexity: TaskComplexity::Standard,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        })
        .unwrap()
    }

    struct World {
        projects: FakeProjects,
        tasks: FakeTasks,
        sessions: FakeSessions,
        logs: FakeLogs,
        quota: FakeQuota,
        telemetry: FakeTelemetry,
        gate: FakeGate,
        notifier: FakeNotifier,
        settings: FakeSettings,
        inputs: FakeInputs,
        terminator: FakeTerminator,
        manual: FakeManualSessions,
        clock: FakeClock,
        runner: Arc<FakeRunner>,
        resolver: FakeResolver,
        providers: Vec<ProviderProfile>,
        mcps: Vec<crate::domain::mcp::McpServerSpec>,
    }

    impl World {
        fn new(tasks: Vec<Task>, outcomes: Vec<SessionOutcome>, gate: FakeGate) -> Self {
            let runner = Arc::new(FakeRunner::new(outcomes));
            let project = |id: &str, kind| {
                Project::new(
                    id,
                    id,
                    format!("~/Projects/{id}"),
                    kind,
                    ProjectPhase::Active,
                )
                .unwrap()
            };
            Self {
                projects: FakeProjects(vec![
                    project("pa", ProjectKind::GitRepository),
                    project("pb", ProjectKind::GitRepository),
                    project("pc", ProjectKind::GitRepository),
                    project("notes", ProjectKind::NonCodeWorkspace),
                ]),
                tasks: FakeTasks(Mutex::new(tasks)),
                sessions: FakeSessions::default(),
                logs: FakeLogs::default(),
                quota: FakeQuota::default(),
                telemetry: FakeTelemetry::default(),
                gate,
                notifier: FakeNotifier::default(),
                settings: FakeSettings::default(),
                inputs: FakeInputs::default(),
                terminator: FakeTerminator::default(),
                manual: FakeManualSessions::default(),
                clock: FakeClock(Mutex::new(1_000)),
                resolver: FakeResolver(runner.clone()),
                runner,
                providers: ProviderProfile::default_reference_profiles(),
                mcps: ZeroBloatMcpSelector::default_catalog(),
            }
        }

        fn ctx(&self) -> GodModeContext<'_> {
            GodModeContext {
                session: SessionUseCaseContext {
                    projects: &self.projects,
                    tasks: &self.tasks,
                    memory: &FakeMemory,
                    sessions: &self.sessions,
                    logs: &self.logs,
                    runners: &self.resolver,
                    providers: &self.providers,
                    runtime_settings: &[],
                    mcp_catalog: &self.mcps,
                    rtk_enabled: false,
                    worktrees: None,
                    attachments: None,
                    permission_mode: Default::default(),
                },
                quotas: &self.quota,
                gate_runner: &self.gate,
                telemetry: &self.telemetry,
                notifier: &self.notifier,
                settings: &self.settings,
                inputs: &self.inputs,
                terminator: &self.terminator,
                manual: &self.manual,
                engine: &DeterministicDecisionEngine,
                clock: &self.clock,
            }
        }

        fn running_manual_session(&self, project_id: &str, task_id: &str, mode: ExecutionMode) {
            self.sessions
                .save(&SessionRecord {
                    id: format!("manual-{task_id}"),
                    project_id: project_id.into(),
                    task_id: task_id.into(),
                    provider_id: "claude-personal".into(),
                    provider_name: "Claude Code".into(),
                    provider_kind: ProviderKind::ClaudeCli,
                    model: "sonnet".into(),
                    effort: ModelEffort::Medium,
                    mode,
                    status: SessionStatus::Running,
                    allowed_mcps: vec![],
                    estimated_mcp_tokens_saved: 0,
                    rtk_enabled: false,
                    log_path: String::new(),
                    tmux_session: (mode == ExecutionMode::Conductor)
                        .then(|| format!("kleiber-{task_id}")),
                    command_preview: "claude".into(),
                    started_at_unix: 1,
                    finished_at_unix: None,
                    exit_code: None,
                    output_summary: String::new(),
                    worktree_path: None,
                })
                .unwrap();
        }
    }

    fn enabled_state() -> Mutex<GodModeState> {
        let mut state = GodModeState::default();
        state.turn_on();
        Mutex::new(state)
    }

    // ---- tests -------------------------------------------------------------------------

    #[test]
    fn ticks_launch_across_projects_without_exceeding_the_limit_or_touching_excluded_and_blocked_tasks(
    ) {
        let mut blocked = new_task("blocked", "pa", TaskPriority::High);
        blocked.block("Waiting for a decision").unwrap();
        let world = World::new(
            vec![
                new_task("a1", "pa", TaskPriority::High),
                new_task("a2", "pa", TaskPriority::High),
                blocked,
                new_task("b1", "pb", TaskPriority::Medium),
                new_task("c1", "pc", TaskPriority::High),
                new_task("manual", "pc", TaskPriority::Low),
            ],
            vec![completed(&["done"])],
            FakeGate::scripted(vec![Some(GateVerdict::Passed)]),
        );
        let ctx = world.ctx();
        world.settings.set_project_excluded("pc", true).unwrap();
        let state = Mutex::new(GodModeState::new(3));

        // Off at launch: nothing happens.
        assert!(plan_god_mode_tick(&ctx, &state).unwrap().is_empty());
        assert_eq!(
            set_god_mode_enabled(&ctx, &state, true).unwrap().status,
            GodModeStatus::Running
        );

        // A manual session counts toward the limit of 3.
        world.running_manual_session("pc", "manual", ExecutionMode::Conductor);
        let launches = plan_god_mode_tick(&ctx, &state).unwrap();
        let ids: Vec<&str> = launches.iter().map(|l| l.task_id.as_str()).collect();
        assert_eq!(ids, vec!["a1", "b1"]);
        assert!(plan_god_mode_tick(&ctx, &state).unwrap().is_empty());
        assert_eq!(
            state.lock().unwrap().snapshot().idle_reason,
            Some(IdleReason::AtCapacity)
        );

        let audit = world.logs.audit_kinds();
        assert_eq!(audit, vec!["Enabled", "Decision", "Decision", "Idle"]);

        let overview = god_mode_overview(&ctx, &state).unwrap();
        assert_eq!(overview.running.len(), 2);
        assert!(overview.running[0].log_path.is_none());
        let queued: Vec<&str> = overview.queued.iter().map(|c| c.task_id.as_str()).collect();
        assert_eq!(queued, vec!["a2"]);
        assert_eq!(overview.excluded_project_ids, vec!["pc".to_string()]);

        // Turning it off stops new launches but keeps in-flight work.
        set_god_mode_enabled(&ctx, &state, false).unwrap();
        assert!(plan_god_mode_tick(&ctx, &state).unwrap().is_empty());
        assert_eq!(state.lock().unwrap().in_flight().len(), 2);
    }

    #[test]
    fn green_run_closes_the_task_and_frees_the_slot_for_the_next_eligible_task() {
        let world = World::new(
            vec![
                new_task("a1", "pa", TaskPriority::High),
                new_task("a2", "pa", TaskPriority::Medium),
            ],
            vec![completed(&["implemented", "gate green"])],
            FakeGate::scripted(vec![Some(GateVerdict::Passed)]),
        );
        let ctx = world.ctx();
        let state = Mutex::new({
            let mut s = GodModeState::new(1);
            s.turn_on();
            s
        });

        let first = plan_god_mode_tick(&ctx, &state).unwrap();
        assert_eq!(first.len(), 1);
        let report = run_god_mode_task(&ctx, &state, &first[0]).unwrap();
        assert_eq!(report.outcome, GodModeTaskOutcome::Done);
        assert_eq!(report.attempts, 1);
        assert_eq!(world.tasks.status("a1"), KanbanStatus::Done);
        assert!(state.lock().unwrap().in_flight().is_empty());
        assert_eq!(world.telemetry.list_telemetry().unwrap().len(), 1);

        // The agent received the unattended brief and ran in Orchestrator mode.
        let request = world.runner.requests.lock().unwrap()[0].clone();
        assert_eq!(request.mode, ExecutionMode::Orchestrator);
        assert!(request.context_pack_md.contains("KLEIBER_NEEDS_INPUT"));

        // Finishing starts the next eligible task without user action.
        let next = plan_god_mode_tick(&ctx, &state).unwrap();
        assert_eq!(next[0].task_id, "a2");
        assert!(world.logs.audit_kinds().contains(&"Outcome".to_string()));
    }

    #[test]
    fn red_gate_retries_up_to_the_cap_then_asks_the_human_and_resumes_with_the_answer() {
        let world = World::new(
            vec![
                new_task("a1", "pa", TaskPriority::High),
                new_task("b1", "pb", TaskPriority::Low),
            ],
            vec![completed(&["tried"])],
            FakeGate::scripted(vec![
                Some(GateVerdict::Failed),
                Some(GateVerdict::Failed),
                Some(GateVerdict::Passed),
            ]),
        );
        let ctx = world.ctx();
        let state = enabled_state();

        let launches = plan_god_mode_tick(&ctx, &state).unwrap();
        let a1 = launches.iter().find(|l| l.task_id == "a1").unwrap();
        let report = run_god_mode_task(&ctx, &state, a1).unwrap();
        assert_eq!(report.outcome, GodModeTaskOutcome::NeedsInput);
        assert_eq!(report.attempts, 2);
        assert_eq!(world.tasks.status("a1"), KanbanStatus::AwaitingDecision);
        let requests = world.inputs.list_input_requests().unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].kind, NeedsInputKind::RetryCapReached);
        assert!(requests[0].question.contains("clippy: 3 warnings"));
        let (title, _, priority) = world.notifier.0.lock().unwrap()[0].clone();
        assert!(title.contains("Retry cap reached"));
        assert_eq!(priority, "high");

        // The blocked task never relaunches while it waits; the rest of the queue continues.
        let waiting = god_mode_overview(&ctx, &state).unwrap();
        assert_eq!(waiting.waiting.len(), 1);
        assert!(plan_god_mode_tick(&ctx, &state).unwrap().is_empty());

        // The user answers in the app: the task is re-queued with the answer in its context.
        let answered = answer_input_request(
            &world.inputs,
            &world.tasks,
            &world.logs,
            &world.clock,
            &requests[0].id,
            "Allow the clippy lint in tests only.",
        )
        .unwrap();
        assert!(!answered.is_open());
        assert_eq!(world.tasks.status("a1"), KanbanStatus::Todo);
        assert!(answer_input_request(
            &world.inputs,
            &world.tasks,
            &world.logs,
            &world.clock,
            "missing",
            "x"
        )
        .is_err());

        let relaunch = plan_god_mode_tick(&ctx, &state).unwrap();
        assert_eq!(relaunch[0].task_id, "a1");
        let report = run_god_mode_task(&ctx, &state, &relaunch[0]).unwrap();
        assert_eq!(report.outcome, GodModeTaskOutcome::Done);
        let last = world
            .runner
            .requests
            .lock()
            .unwrap()
            .last()
            .cloned()
            .unwrap();
        assert!(last
            .context_pack_md
            .contains("Allow the clippy lint in tests only."));
        assert!(world.logs.audit_kinds().contains(&"Answered".to_string()));
    }

    #[test]
    fn agent_questions_escalate_immediately_and_missing_verification_goes_to_review() {
        let world = World::new(
            vec![
                new_task("a1", "pa", TaskPriority::High),
                new_task("n1", "notes", TaskPriority::Low),
            ],
            vec![
                completed(&["KLEIBER_NEEDS_CREDENTIAL: Stripe test key"]),
                completed(&["notes written"]),
            ],
            FakeGate::scripted(vec![None]),
        );
        let ctx = world.ctx();
        let state = enabled_state();
        let launches = plan_god_mode_tick(&ctx, &state).unwrap();
        assert_eq!(launches.len(), 2);

        let asked = run_god_mode_task(&ctx, &state, &launches[0]).unwrap();
        assert_eq!(asked.outcome, GodModeTaskOutcome::NeedsInput);
        assert_eq!(asked.attempts, 1);
        let request = &world.inputs.list_input_requests().unwrap()[0];
        assert_eq!(request.kind, NeedsInputKind::CredentialRequired);
        assert_eq!(request.question, "Stripe test key");

        // No verification available: never Done, handed to a human instead.
        let review = run_god_mode_task(&ctx, &state, &launches[1]).unwrap();
        assert_eq!(review.outcome, GodModeTaskOutcome::HumanReview);
        assert_eq!(world.tasks.status("n1"), KanbanStatus::Verification);
        assert!(world
            .notifier
            .0
            .lock()
            .unwrap()
            .iter()
            .any(|(title, _, _)| title.contains("ready for review")));
    }

    #[test]
    fn rate_limits_fail_over_then_exhausted_providers_escalate_and_pause_the_scheduler() {
        let world = World::new(
            vec![
                new_task("a1", "pa", TaskPriority::High),
                new_task("b1", "pb", TaskPriority::Low),
            ],
            vec![rate_limited()],
            FakeGate::scripted(vec![Some(GateVerdict::Passed)]),
        );
        let ctx = world.ctx();
        let state = Mutex::new({
            let mut s = GodModeState::new(1);
            s.turn_on();
            s
        });

        let launches = plan_god_mode_tick(&ctx, &state).unwrap();
        let report = run_god_mode_task(&ctx, &state, &launches[0]).unwrap();
        assert_eq!(report.outcome, GodModeTaskOutcome::NeedsInput);
        assert_eq!(
            report.session_ids.len(),
            2,
            "failed over once before giving up"
        );
        let providers: Vec<String> = world
            .runner
            .requests
            .lock()
            .unwrap()
            .iter()
            .map(|r| r.recommendation.provider_id.clone())
            .collect();
        assert_eq!(providers, vec!["claude-personal", "antigravity"]);
        assert_eq!(
            world.inputs.list_input_requests().unwrap()[0].kind,
            NeedsInputKind::ProvidersExhausted
        );

        // Every provider is out of quota: the scheduler pauses instead of launching b1.
        assert!(plan_god_mode_tick(&ctx, &state).unwrap().is_empty());
        assert_eq!(
            state.lock().unwrap().snapshot().status,
            GodModeStatus::PausedForQuota
        );
    }

    #[test]
    fn quota_lost_before_launch_fails_over_and_then_escalates_as_exhausted() {
        let world = World::new(
            vec![
                new_task("a1", "pa", TaskPriority::High),
                new_task("b1", "pb", TaskPriority::Low),
            ],
            vec![completed(&["done"])],
            FakeGate::scripted(vec![Some(GateVerdict::Passed)]),
        );
        let ctx = world.ctx();
        let state = Mutex::new({
            let mut s = GodModeState::new(2);
            s.turn_on();
            s
        });
        let drain = |id: &str| {
            set_provider_quota(ctx.quotas, ctx.session.providers, id, 0, None).unwrap();
        };
        let launches = plan_god_mode_tick(&ctx, &state).unwrap();
        assert_eq!(launches.len(), 2);

        // The planned provider ran out between planning and launching.
        drain(&launches[0].recommendation.provider_id);
        let report = run_god_mode_task(&ctx, &state, &launches[0]).unwrap();
        assert_eq!(report.outcome, GodModeTaskOutcome::Done);

        for provider in ctx.session.providers {
            drain(&provider.id);
        }
        let report = run_god_mode_task(&ctx, &state, &launches[1]).unwrap();
        assert_eq!(report.outcome, GodModeTaskOutcome::NeedsInput);
        assert_eq!(
            world.inputs.list_input_requests().unwrap()[0].kind,
            NeedsInputKind::ProvidersExhausted
        );
    }

    #[test]
    fn stop_all_terminates_god_mode_sessions_and_leaves_manual_sessions_untouched() {
        let world = World::new(
            vec![
                new_task("a1", "pa", TaskPriority::High),
                new_task("manual", "pb", TaskPriority::Low),
            ],
            vec![completed(&["done"])],
            FakeGate::scripted(vec![Some(GateVerdict::Passed)]),
        );
        let ctx = world.ctx();
        let state = Arc::new(enabled_state());
        world.running_manual_session("pb", "manual", ExecutionMode::Orchestrator);

        // The kill switch fires while the God Mode session runs.
        let launches = plan_god_mode_tick(&ctx, &state).unwrap();
        assert_eq!(launches.len(), 1);
        let hook_state = state.clone();
        let sessions_seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let seen = sessions_seen.clone();
        *world.runner.on_launch.lock().unwrap() = Some(Box::new(move || {
            seen.lock().unwrap().push("launched".into());
            hook_state.lock().unwrap().stop_all();
        }));

        let report = run_god_mode_task(&ctx, &state, &launches[0]).unwrap();
        assert_eq!(report.outcome, GodModeTaskOutcome::Cancelled);
        assert_eq!(sessions_seen.lock().unwrap().len(), 1);
        assert_eq!(world.tasks.status("a1"), KanbanStatus::Todo);
        let stopped = world
            .sessions
            .find_by_id(&report.session_ids[0])
            .unwrap()
            .unwrap();
        assert_eq!(stopped.status, SessionStatus::Failed);
        assert!(stopped.output_summary.contains("kill switch"));

        // Explicit Stop all: terminates the live God Mode session only.
        set_god_mode_enabled(&ctx, &state, true).unwrap();
        let again = plan_god_mode_tick(&ctx, &state).unwrap();
        assert_eq!(again[0].task_id, "a1");
        world
            .sessions
            .save(&SessionRecord {
                id: "god-live".into(),
                task_id: "a1".into(),
                project_id: "pa".into(),
                ..world.sessions.find_by_id("manual-manual").unwrap().unwrap()
            })
            .unwrap();
        let report = stop_all_god_mode(&ctx, &state).unwrap();
        assert_eq!(report.stopped_tasks, vec!["a1".to_string()]);
        assert_eq!(report.terminated_sessions, vec!["god-live".to_string()]);
        assert_eq!(
            world.terminator.0.lock().unwrap().as_slice(),
            &["god-live".to_string()]
        );
        assert_eq!(
            world
                .sessions
                .find_by_id("manual-manual")
                .unwrap()
                .unwrap()
                .status,
            SessionStatus::Running
        );
        assert!(!state.lock().unwrap().is_enabled());
        assert!(plan_god_mode_tick(&ctx, &state).unwrap().is_empty());
        assert!(world.logs.audit_kinds().contains(&"StopAll".to_string()));
    }

    #[test]
    fn restart_reconciliation_closes_orphaned_autonomous_sessions_and_requeues_tasks() {
        let mut in_progress = new_task("a1", "pa", TaskPriority::High);
        in_progress
            .move_to(KanbanStatus::InProgress, &HashSet::new())
            .unwrap();
        let world = World::new(
            vec![in_progress, new_task("c1", "pb", TaskPriority::Low)],
            vec![completed(&[])],
            FakeGate::scripted(vec![None]),
        );
        world.running_manual_session("pa", "a1", ExecutionMode::Orchestrator);
        world.running_manual_session("pb", "c1", ExecutionMode::Conductor);

        let interrupted = reconcile_interrupted_sessions(
            &world.sessions,
            &world.tasks,
            &world.logs,
            &world.clock,
        )
        .unwrap();
        assert_eq!(interrupted, vec!["manual-a1".to_string()]);
        assert_eq!(world.tasks.status("a1"), KanbanStatus::Todo);
        let orphan = world.sessions.find_by_id("manual-a1").unwrap().unwrap();
        assert_eq!(orphan.status, SessionStatus::Failed);
        // Live tmux Conductor sessions legitimately survive restarts.
        assert_eq!(
            world
                .sessions
                .find_by_id("manual-c1")
                .unwrap()
                .unwrap()
                .status,
            SessionStatus::Running
        );
        assert_eq!(world.logs.audit_kinds(), vec!["Interrupted"]);
        // A fresh scheduler never resumes by itself.
        assert_eq!(
            GodModeState::default().snapshot().status,
            GodModeStatus::Off
        );
    }

    #[test]
    fn project_opt_out_is_validated_and_persisted() {
        let world = World::new(
            vec![new_task("a1", "pa", TaskPriority::High)],
            vec![completed(&[])],
            FakeGate::scripted(vec![None]),
        );
        let ctx = world.ctx();
        assert_eq!(
            set_project_god_mode_excluded(&ctx, "pa", true).unwrap(),
            vec!["pa".to_string()]
        );
        let state = enabled_state();
        assert!(plan_god_mode_tick(&ctx, &state).unwrap().is_empty());
        assert_eq!(
            state.lock().unwrap().snapshot().idle_reason,
            Some(IdleReason::NoEligibleTasks)
        );
        assert!(set_project_god_mode_excluded(&ctx, "pa", false)
            .unwrap()
            .is_empty());
        assert!(set_project_god_mode_excluded(&ctx, "ghost", true).is_err());
        assert_eq!(plan_god_mode_tick(&ctx, &state).unwrap().len(), 1);
    }

    #[test]
    fn launch_failures_retry_and_then_escalate() {
        let world = World::new(
            vec![new_task("a1", "pa", TaskPriority::High)],
            vec![completed(&[])],
            FakeGate::scripted(vec![Some(GateVerdict::Passed)]),
        );
        let ctx = world.ctx();
        let state = enabled_state();
        let launches = plan_god_mode_tick(&ctx, &state).unwrap();
        // A manual session on the same task makes every God Mode launch fail.
        world.running_manual_session("pa", "a1", ExecutionMode::Conductor);
        let report = run_god_mode_task(&ctx, &state, &launches[0]).unwrap();
        assert_eq!(report.outcome, GodModeTaskOutcome::NeedsInput);
        assert!(report.session_ids.is_empty());
        assert_eq!(report.attempts, 2);
        assert!(world.inputs.list_input_requests().unwrap()[0]
            .question
            .contains("Session failed"));

        let missing = LaunchDecision {
            task_id: "ghost".into(),
            ..launches[0].clone()
        };
        assert!(run_god_mode_task(&ctx, &state, &missing).is_err());
        assert!(world.logs.audit_kinds().contains(&"Outcome".to_string()));
    }

    #[test]
    fn skips_unsupported_providers_in_tick_planning_and_switch_provider_failover() {
        use crate::domain::routing::ModelTiers;

        let mut world = World::new(
            vec![
                new_task("a1", "pa", TaskPriority::High),
                new_task("b1", "pb", TaskPriority::Medium),
                new_task("c1", "pc", TaskPriority::Low),
            ],
            vec![
                rate_limited(),
                completed(&["finished on supported alternate"]),
                rate_limited(),
            ],
            FakeGate::scripted(vec![Some(GateVerdict::Passed)]),
        );
        // Supported providers have lower quota than enabled unsupported providers.
        world.providers[0].available_quota_pct = 60; // antigravity (AgyCli)
        world.providers[1].available_quota_pct = 80; // claude-personal (ClaudeCli)
        world.providers.push(ProviderProfile {
            id: "openrouter".into(),
            display_name: "OpenRouter".into(),
            kind: ProviderKind::OpenAiCompatibleApi,
            enabled: true,
            available_quota_pct: 100,
            models: ModelTiers {
                light: "or-light".into(),
                standard: "or-std".into(),
                deep: "or-deep".into(),
            },
        });
        world.providers.push(ProviderProfile {
            id: "acp-agent".into(),
            display_name: "ACP Agent".into(),
            kind: ProviderKind::Acp,
            enabled: true,
            available_quota_pct: 100,
            models: ModelTiers {
                light: "acp-l".into(),
                standard: "acp-s".into(),
                deep: "acp-d".into(),
            },
        });

        let ctx = world.ctx();
        let state = Mutex::new({
            let mut s = GodModeState::new(1);
            s.turn_on();
            s
        });

        // 1. plan_god_mode_tick ignores 100%-quota unsupported providers and picks claude-personal (80%).
        let launches = plan_god_mode_tick(&ctx, &state).unwrap();
        assert_eq!(launches.len(), 1);
        assert_eq!(launches[0].recommendation.provider_id, "claude-personal");

        // 2. Rate limit on claude-personal triggers SwitchProvider, which skips unsupported providers
        //    and fails over to antigravity (60%) to complete the task.
        let report = run_god_mode_task(&ctx, &state, &launches[0]).unwrap();
        assert_eq!(report.outcome, GodModeTaskOutcome::Done);
        let tried: Vec<String> = world
            .runner
            .requests
            .lock()
            .unwrap()
            .iter()
            .map(|r| r.recommendation.provider_id.clone())
            .collect();
        assert_eq!(tried, vec!["claude-personal", "antigravity"]);

        // 3. On the next task, antigravity hits rate_limited(); SwitchProvider sees no supported
        //    providers left (even though openrouter & acp-agent have 100%) and escalates cleanly,
        //    after which plan_god_mode_tick pauses for QuotaExhausted.
        let second = plan_god_mode_tick(&ctx, &state).unwrap();
        assert_eq!(second[0].recommendation.provider_id, "antigravity");
        let exhausted_report = run_god_mode_task(&ctx, &state, &second[0]).unwrap();
        assert_eq!(exhausted_report.outcome, GodModeTaskOutcome::NeedsInput);
        assert_eq!(
            world.inputs.list_input_requests().unwrap()[0].kind,
            NeedsInputKind::ProvidersExhausted
        );

        assert!(plan_god_mode_tick(&ctx, &state).unwrap().is_empty());
        assert_eq!(
            state.lock().unwrap().snapshot().status,
            GodModeStatus::PausedForQuota
        );
    }

    #[test]
    fn idle_manual_sessions_do_not_starve_god_mode_slots_while_working_ones_do() {
        let world = World::new(
            vec![
                new_task("m1", "pc", TaskPriority::Low),
                new_task("m2", "pc", TaskPriority::Low),
                new_task("m3", "pc", TaskPriority::Low),
                new_task("a1", "pa", TaskPriority::High),
                new_task("b1", "pb", TaskPriority::High),
            ],
            vec![completed(&["ok"])],
            FakeGate::scripted(vec![Some(GateVerdict::Passed)]),
        );
        for task_id in ["m1", "m2", "m3"] {
            world.running_manual_session("pc", task_id, ExecutionMode::Conductor);
            world.manual.set_pane(
                &format!("kleiber-{task_id}"),
                "All tests pass.\n──────────\n❯ \n──────────\nshift+tab to cycle",
            );
        }
        let ctx = world.ctx();
        let state = Mutex::new({
            let mut s = GodModeState::new(2);
            s.turn_on();
            s
        });

        let overview = god_mode_overview(&ctx, &state).unwrap();
        assert_eq!(overview.manual_sessions.len(), 3);
        assert_eq!(overview.manual_active_count, 0);
        assert!(overview.manual_sessions.iter().all(|m| !m.occupies_slot));
        assert!(overview
            .queued
            .iter()
            .all(|c| !matches!(c.task_id.as_str(), "m1" | "m2" | "m3")));

        // 3 idle manual sessions must not block the 2-slot God Mode queue.
        let launches = plan_god_mode_tick(&ctx, &state).unwrap();
        let ids: Vec<&str> = launches.iter().map(|l| l.task_id.as_str()).collect();
        assert_eq!(ids, vec!["a1", "b1"]);

        // Now mark one manual session actively working; it must occupy a slot.
        let state2 = Mutex::new({
            let mut s = GodModeState::new(2);
            s.turn_on();
            s
        });
        world.manual.set_pane(
            "kleiber-m1",
            "Running tests...\n⠋ working (esc to interrupt)",
        );
        world
            .manual
            .set_capture_error("kleiber-m2", "tmux unavailable");
        let overview2 = god_mode_overview(&ctx, &state2).unwrap();
        assert_eq!(overview2.manual_active_count, 2);
        assert!(plan_god_mode_tick(&ctx, &state2).unwrap().is_empty());
        assert_eq!(
            state2.lock().unwrap().snapshot().idle_reason,
            Some(IdleReason::AtCapacity)
        );
    }

    #[test]
    fn supervise_manual_sessions_handles_green_red_unverified_questions_and_exclusions() {
        let mut t_green = new_task("t-green", "pa", TaskPriority::High);
        t_green
            .move_to(KanbanStatus::InProgress, &HashSet::new())
            .unwrap();
        let mut t_red = new_task("t-red", "pb", TaskPriority::High);
        t_red
            .move_to(KanbanStatus::InProgress, &HashSet::new())
            .unwrap();
        let mut t_question = new_task("t-ask", "pa", TaskPriority::Medium);
        t_question
            .move_to(KanbanStatus::InProgress, &HashSet::new())
            .unwrap();
        let mut t_wait = new_task("t-wait", "pb", TaskPriority::Medium);
        t_wait
            .move_to(KanbanStatus::InProgress, &HashSet::new())
            .unwrap();
        let mut t_notes = new_task("t-notes", "notes", TaskPriority::Low);
        t_notes
            .move_to(KanbanStatus::InProgress, &HashSet::new())
            .unwrap();
        let mut t_excl = new_task("t-excl", "pc", TaskPriority::Low);
        t_excl
            .move_to(KanbanStatus::InProgress, &HashSet::new())
            .unwrap();

        let world = World::new(
            vec![t_green, t_red, t_question, t_wait, t_notes, t_excl],
            vec![completed(&["ok"])],
            FakeGate::scripted(vec![
                Some(GateVerdict::Passed),
                Some(GateVerdict::Failed),
                None,
            ]),
        );
        world.settings.set_project_excluded("pc", true).unwrap();

        world.running_manual_session("pa", "t-green", ExecutionMode::Conductor);
        world.manual.set_pane(
            "kleiber-t-green",
            "Implemented feature and verified locally.\n──────────\n❯ \n──────────\nshift+tab to cycle",
        );

        world.running_manual_session("pb", "t-red", ExecutionMode::Conductor);
        world.manual.set_pane(
            "kleiber-t-red",
            "Edited files.\n──────────\n> \n──────────\n? for shortcuts",
        );

        world.running_manual_session("pa", "t-ask", ExecutionMode::Conductor);
        world.manual.set_pane(
            "kleiber-t-ask",
            "Everything is green.\nShould I publish release v0.1.28 now?\n──────────\n› \n──────────\nGPT-5 · ~/repo",
        );

        world.running_manual_session("pb", "t-wait", ExecutionMode::Conductor);
        world.manual.set_pane(
            "kleiber-t-wait",
            "Running command\nDo you want to proceed?\n1. Yes\n2. Allow once",
        );

        world.running_manual_session("notes", "t-notes", ExecutionMode::Conductor);
        world.manual.set_pane(
            "kleiber-t-notes",
            "Drafted the architecture memo.\n──────────\n❯ \n──────────\nshift+tab to cycle",
        );

        world.running_manual_session("pc", "t-excl", ExecutionMode::Conductor);
        world.manual.set_pane(
            "kleiber-t-excl",
            "Finished work.\n──────────\n❯ \n──────────\nshift+tab to cycle",
        );

        let ctx = world.ctx();
        let off = Mutex::new(GodModeState::new(4));
        assert!(supervise_manual_sessions(&ctx, &off).unwrap().is_empty());

        let state = enabled_state();
        let actions = supervise_manual_sessions(&ctx, &state).unwrap();
        assert_eq!(actions.len(), 5);

        // t-green closed and tmux terminated.
        assert_eq!(
            world.tasks.find_by_id("t-green").unwrap().unwrap().status(),
            KanbanStatus::Done
        );
        assert_eq!(
            *world.manual.closed.lock().unwrap(),
            vec!["kleiber-t-green".to_string()]
        );

        // Excluded project pc was never touched.
        assert_eq!(
            world.tasks.find_by_id("t-excl").unwrap().unwrap().status(),
            KanbanStatus::InProgress
        );

        // Escalations recorded once for t-red, t-ask, t-wait, t-notes.
        let requests = world.inputs.list_input_requests().unwrap();
        let escalated_tasks: HashSet<&str> = requests.iter().map(|r| r.task_id.as_str()).collect();
        assert_eq!(
            escalated_tasks,
            ["t-red", "t-ask", "t-wait", "t-notes"]
                .into_iter()
                .collect()
        );
        let red_req = requests.iter().find(|r| r.task_id == "t-red").unwrap();
        assert_eq!(red_req.kind, NeedsInputKind::RetryCapReached);
        let ask_req = requests.iter().find(|r| r.task_id == "t-ask").unwrap();
        assert!(ask_req.question.contains("publish release v0.1.28"));

        // Second pass with unchanged panes produces zero duplicate actions.
        assert!(supervise_manual_sessions(&ctx, &state).unwrap().is_empty());

        // When a previously escalated manual session resumes working (e.g. background shell / CI),
        // supervision automatically clears its pending InputRequest and returns it to InProgress.
        world.manual.set_pane(
            "kleiber-t-red",
            "Reinstalled dependencies and pushed fix.\n* Baked for 2m · done · 1 shell still running\n──────────\n❯ \n──────────\n▸▸ auto mode on · 1 shell",
        );
        let resumed = supervise_manual_sessions(&ctx, &state).unwrap();
        assert_eq!(
            resumed,
            vec![ManualSupervisionAction::ResumedWorking {
                session_id: "manual-t-red".to_string(),
                task_id: "t-red".to_string(),
            }]
        );
        assert_eq!(
            world.tasks.find_by_id("t-red").unwrap().unwrap().status(),
            KanbanStatus::InProgress
        );
        assert!(world
            .inputs
            .list_input_requests()
            .unwrap()
            .into_iter()
            .filter(|r| r.task_id == "t-red")
            .all(|r| !r.is_open()));
    }

    #[test]
    fn answering_live_manual_request_sends_to_tmux_and_suspend_keeps_task_open() {
        let mut t1 = new_task("t1", "pa", TaskPriority::High);
        t1.move_to(KanbanStatus::InProgress, &HashSet::new())
            .unwrap();
        let t2 = new_task("t2", "pb", TaskPriority::Medium);

        let world = World::new(
            vec![t1, t2],
            vec![completed(&["ok"])],
            FakeGate::scripted(vec![Some(GateVerdict::Passed)]),
        );
        world.running_manual_session("pa", "t1", ExecutionMode::Conductor);
        let req_live = InputRequest::open(
            "t1",
            "pa",
            NeedsInputKind::DecisionRequired,
            "Waiting",
            "Proceed with release?",
            10,
        )
        .unwrap();
        world.inputs.save_input_request(&req_live).unwrap();
        block_task(&world.tasks, "t1", &req_live.blocker_text()).unwrap();

        let req_queued = InputRequest::open(
            "t2",
            "pb",
            NeedsInputKind::DecisionRequired,
            "Waiting",
            "SQLite or JSON?",
            11,
        )
        .unwrap();
        world.inputs.save_input_request(&req_queued).unwrap();
        block_task(&world.tasks, "t2", &req_queued.blocker_text()).unwrap();

        let ctx = world.ctx();
        let state = enabled_state();
        state
            .lock()
            .unwrap()
            .record_manual_fingerprint("manual-t1", "fp-1");

        // Answering a task with a live manual session sends directly to tmux and clears fingerprint.
        let answered =
            answer_input_request_with_dispatch(&ctx, &state, &req_live.id, "Yes, release it")
                .unwrap();
        assert!(!answered.is_open());
        assert_eq!(
            *world.manual.sent.lock().unwrap(),
            vec![("kleiber-t1".to_string(), "Yes, release it".to_string())]
        );
        assert!(!state
            .lock()
            .unwrap()
            .is_manual_fingerprint_seen("manual-t1", "fp-1"));
        assert_eq!(
            world.tasks.find_by_id("t1").unwrap().unwrap().status(),
            KanbanStatus::InProgress
        );

        // Answering a task without a live manual session re-queues it to Todo.
        answer_input_request_with_dispatch(&ctx, &state, &req_queued.id, "SQLite").unwrap();
        assert_eq!(
            world.tasks.find_by_id("t2").unwrap().unwrap().status(),
            KanbanStatus::Todo
        );

        // Suspending the live manual session closes tmux, completes the session, and leaves t1 open.
        let suspended = suspend_manual_session(&ctx, &state, "manual-t1").unwrap();
        assert_eq!(suspended.status, SessionStatus::Completed);
        assert!(suspended.output_summary.contains("Resume"));
        assert_eq!(
            *world.manual.closed.lock().unwrap(),
            vec!["kleiber-t1".to_string()]
        );
        assert_eq!(
            world.tasks.find_by_id("t1").unwrap().unwrap().status(),
            KanbanStatus::InProgress
        );
        assert!(suspend_manual_session(&ctx, &state, "manual-t1").is_err());
        assert!(suspend_manual_session(&ctx, &state, "missing").is_err());

        // Auto-resolving open requests when a task is marked Done.
        let extra = InputRequest::open(
            "t1",
            "pa",
            NeedsInputKind::DecisionRequired,
            "r",
            "Still needed?",
            99,
        )
        .unwrap();
        world.inputs.save_input_request(&extra).unwrap();
        let resolved =
            resolve_open_input_requests_for_task(&world.inputs, "t1", "Task marked Done.", 100)
                .unwrap();
        assert_eq!(resolved, 1);
        assert!(world
            .inputs
            .list_input_requests()
            .unwrap()
            .iter()
            .all(|r| !r.is_open()));
    }

    #[test]
    fn running_overview_extracts_clean_last_activity_from_structured_and_plain_logs() {
        let world = World::new(
            vec![new_task("a1", "pa", TaskPriority::High)],
            vec![completed(&["ok"])],
            FakeGate::scripted(vec![Some(GateVerdict::Passed)]),
        );
        let ctx = world.ctx();
        let state = enabled_state();
        let launches = plan_god_mode_tick(&ctx, &state).unwrap();
        assert_eq!(launches.len(), 1);
        state.lock().unwrap().attach_session("a1", "sess-live-1");

        world
            .logs
            .append(
                "sess-live-1",
                &SessionLogEntry {
                    timestamp_unix: 1,
                    stream: "agent".into(),
                    message: r#"{"type":"item.completed","item":{"type":"command_execution","command":"cargo test"}}"#.into(),
                },
            )
            .unwrap();
        world
            .logs
            .append(
                "sess-live-1",
                &SessionLogEntry {
                    timestamp_unix: 2,
                    stream: "agent".into(),
                    message: r#"{"type":"thread.started"}"#.into(),
                },
            )
            .unwrap();
        let overview = god_mode_overview(&ctx, &state).unwrap();
        assert_eq!(
            overview.running[0].last_activity.as_deref(),
            Some("Ran cargo test")
        );

        world
            .logs
            .append(
                "sess-live-1",
                &SessionLogEntry {
                    timestamp_unix: 3,
                    stream: "agent".into(),
                    message: r#"{"type":"assistant","message":{"content":[{"type":"text","text":"All checks are green."}]}}"#.into(),
                },
            )
            .unwrap();
        let overview = god_mode_overview(&ctx, &state).unwrap();
        assert_eq!(
            overview.running[0].last_activity.as_deref(),
            Some("All checks are green.")
        );
    }
}
