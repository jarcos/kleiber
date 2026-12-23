//! God Mode: autonomous, portfolio-wide task execution.
//!
//! Everything here is pure: eligibility rules, the pluggable [`DecisionEngine`] port with its
//! deterministic v1 adapter, the in-memory scheduler aggregate ([`GodModeState`]), the
//! per-attempt outcome policy, human input requests, and the audit trail record.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::domain::gate::GateVerdict;
use crate::domain::project::{Project, ProjectKind};
use crate::domain::routing::{ModelRecommendation, ProviderProfile, RoutingPolicy, TaskComplexity};
use crate::domain::session::{detect_waiting_for_input, strip_ansi_and_osc};
use crate::domain::task::{EligibleTaskSelector, Task, TaskPriority};

/// Default global limit of simultaneous sessions (manual sessions count toward it).
pub const DEFAULT_MAX_CONCURRENT_SESSIONS: usize = 2;
/// Hard upper bound for the configurable global limit.
pub const MAX_CONCURRENT_SESSIONS_CAP: usize = 8;
/// Gate attempts per task before God Mode escalates to a human.
pub const MAX_GATE_ATTEMPTS: u8 = crate::domain::orchestrator::BatchPolicy::MAX_RETRIES_PER_TASK;

/// Clamps a requested global concurrency limit into `1..=MAX_CONCURRENT_SESSIONS_CAP`.
pub fn clamp_max_concurrent(requested: usize) -> usize {
    requested.clamp(1, MAX_CONCURRENT_SESSIONS_CAP)
}

// ---------------------------------------------------------------------------------------------
// Eligibility
// ---------------------------------------------------------------------------------------------

/// A task God Mode may start, enriched with the facts the decision engine needs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GodModeCandidate {
    pub task_id: String,
    pub project_id: String,
    pub title: String,
    pub priority: TaskPriority,
    pub complexity: TaskComplexity,
    /// 0 = oldest task on the board.
    pub age_rank: usize,
}

/// Pure eligibility rules: ready (`Todo`), unblocked, dependencies done, project not opted out.
pub struct GodModeEligibility;

impl GodModeEligibility {
    /// `tasks` must be ordered oldest first; that order becomes each candidate's `age_rank`.
    pub fn candidates(
        projects: &[Project],
        tasks: &[Task],
        excluded_project_ids: &HashSet<String>,
    ) -> Vec<GodModeCandidate> {
        let known_projects: HashSet<&str> = projects.iter().map(Project::id).collect();
        EligibleTaskSelector::eligible_with_indices(tasks)
            .filter(|(_, t)| known_projects.contains(t.project_id()))
            .filter(|(_, t)| !excluded_project_ids.contains(t.project_id()))
            .map(|(age_rank, t)| GodModeCandidate {
                task_id: t.id().to_string(),
                project_id: t.project_id().to_string(),
                title: t.title().to_string(),
                priority: t.priority(),
                complexity: t.complexity(),
                age_rank,
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------------------------
// Decision engine port
// ---------------------------------------------------------------------------------------------

/// A session currently occupying one global concurrency slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunningSlot {
    pub project_id: String,
    pub task_id: String,
    /// True when God Mode started it (at most one per project).
    pub god_mode: bool,
}

/// Everything a decision engine may look at to pick the next task.
pub struct DecisionContext<'a> {
    pub candidates: &'a [GodModeCandidate],
    /// Provider profiles enriched with live quota percentages.
    pub providers: &'a [ProviderProfile],
    pub running: &'a [RunningSlot],
    pub max_concurrent: usize,
    /// Unix time God Mode last launched a task per project (fair spread across projects).
    pub last_served_by_project: &'a HashMap<String, u64>,
}

/// What to start next and on which provider/model, with an auditable reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchDecision {
    pub task_id: String,
    pub project_id: String,
    pub task_title: String,
    pub recommendation: ModelRecommendation,
    pub reason: String,
}

/// Why God Mode is not launching anything right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdleReason {
    AtCapacity,
    NoEligibleTasks,
    EligibleProjectsBusy,
    QuotaExhausted,
}

impl IdleReason {
    pub fn describe(self) -> &'static str {
        match self {
            Self::AtCapacity => "Global session limit reached; waiting for a slot.",
            Self::NoEligibleTasks => "No ready, unblocked tasks in opted-in projects.",
            Self::EligibleProjectsBusy => {
                "Every project with ready tasks already runs a God Mode session."
            }
            Self::QuotaExhausted => "Every provider is out of quota; paused until quota returns.",
        }
    }
}

/// Result of asking a decision engine for the next move.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum GodModeDecision {
    Launch(LaunchDecision),
    Idle { reason: IdleReason },
}

/// Domain port: picks the next task and provider/model. The v1 adapter is deterministic; an
/// LLM or external engine can implement this trait later without domain changes.
pub trait DecisionEngine: Send + Sync {
    fn decide(&self, ctx: &DecisionContext<'_>) -> GodModeDecision;
}

/// Deterministic v1 engine: priority, then fair spread across projects, then age.
///
/// The manual task-list order (`domain::task_order`) is deliberately NOT an input: unattended
/// picking never depends on how the operator arranged the list.
/// Provider and model choice is delegated to the existing [`RoutingPolicy`].
pub struct DeterministicDecisionEngine;

impl DecisionEngine for DeterministicDecisionEngine {
    fn decide(&self, ctx: &DecisionContext<'_>) -> GodModeDecision {
        if ctx.running.len() >= ctx.max_concurrent {
            return GodModeDecision::Idle {
                reason: IdleReason::AtCapacity,
            };
        }
        if ctx.candidates.is_empty() {
            return GodModeDecision::Idle {
                reason: IdleReason::NoEligibleTasks,
            };
        }

        let running_tasks: HashSet<&str> = ctx.running.iter().map(|s| s.task_id.as_str()).collect();
        let god_mode_projects: HashSet<&str> = ctx
            .running
            .iter()
            .filter(|s| s.god_mode)
            .map(|s| s.project_id.as_str())
            .collect();
        let running_per_project =
            |pid: &str| ctx.running.iter().filter(|s| s.project_id == pid).count();

        let Some(chosen) = ctx
            .candidates
            .iter()
            .filter(|c| !running_tasks.contains(c.task_id.as_str()))
            .filter(|c| !god_mode_projects.contains(c.project_id.as_str()))
            .min_by_key(|c| {
                (
                    c.priority,
                    running_per_project(&c.project_id),
                    ctx.last_served_by_project
                        .get(&c.project_id)
                        .copied()
                        .unwrap_or(0),
                    c.age_rank,
                )
            })
        else {
            return GodModeDecision::Idle {
                reason: IdleReason::EligibleProjectsBusy,
            };
        };

        let Ok(recommendation) = RoutingPolicy::recommend(chosen.complexity, ctx.providers) else {
            return GodModeDecision::Idle {
                reason: IdleReason::QuotaExhausted,
            };
        };

        let reason = format!(
            "{:?} priority, oldest-first with fair project spread; routed to {} ({}): {}",
            chosen.priority,
            recommendation.provider_name,
            recommendation.model,
            recommendation.reason
        );
        GodModeDecision::Launch(LaunchDecision {
            task_id: chosen.task_id.clone(),
            project_id: chosen.project_id.clone(),
            task_title: chosen.title.clone(),
            recommendation,
            reason,
        })
    }
}

// ---------------------------------------------------------------------------------------------
// Scheduler aggregate
// ---------------------------------------------------------------------------------------------

/// A task God Mode has dispatched and is still working on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InFlightTask {
    pub task_id: String,
    pub project_id: String,
    pub task_title: String,
    pub provider_id: String,
    pub provider_name: String,
    pub model: String,
    pub started_at_unix: u64,
    pub session_id: Option<String>,
    pub cancelled: bool,
}

/// Overall scheduler status shown in the header and tray.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GodModeStatus {
    Off,
    Running,
    PausedForQuota,
}

/// Serializable read model of the scheduler.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GodModeSnapshot {
    pub status: GodModeStatus,
    pub enabled: bool,
    pub max_concurrent: usize,
    pub in_flight: Vec<InFlightTask>,
    pub idle_reason: Option<IdleReason>,
}

impl GodModeSnapshot {
    /// Short status line for the tray menu and tooltip.
    pub fn headline(&self) -> String {
        match self.status {
            GodModeStatus::Off => "God Mode: Off".to_string(),
            GodModeStatus::PausedForQuota => "God Mode: Paused (quota exhausted)".to_string(),
            GodModeStatus::Running => format!(
                "God Mode: On ({} running, limit {})",
                self.in_flight.len(),
                self.max_concurrent
            ),
        }
    }
}

/// In-memory scheduler aggregate. It always starts `Off`, so an app restart never resumes
/// God Mode by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GodModeState {
    enabled: bool,
    max_concurrent: usize,
    in_flight: Vec<InFlightTask>,
    last_served_by_project: HashMap<String, u64>,
    idle_reason: Option<IdleReason>,
    supervised_fingerprints: HashMap<String, String>,
}

impl Default for GodModeState {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_CONCURRENT_SESSIONS)
    }
}

impl GodModeState {
    pub fn new(max_concurrent: usize) -> Self {
        Self {
            enabled: false,
            max_concurrent: clamp_max_concurrent(max_concurrent),
            in_flight: Vec::new(),
            last_served_by_project: HashMap::new(),
            idle_reason: None,
            supervised_fingerprints: HashMap::new(),
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn max_concurrent(&self) -> usize {
        self.max_concurrent
    }

    pub fn set_max_concurrent(&mut self, requested: usize) {
        self.max_concurrent = clamp_max_concurrent(requested);
    }

    pub fn turn_on(&mut self) {
        self.enabled = true;
        self.idle_reason = None;
    }

    /// Stops new launches; tasks already in flight finish normally.
    pub fn turn_off(&mut self) {
        self.enabled = false;
        self.idle_reason = None;
    }

    /// Kill switch: turns God Mode off and flags every in-flight task as cancelled.
    /// Returns the tasks whose sessions must be terminated.
    pub fn stop_all(&mut self) -> Vec<InFlightTask> {
        self.enabled = false;
        self.idle_reason = None;
        for task in &mut self.in_flight {
            task.cancelled = true;
        }
        self.in_flight.clone()
    }

    pub fn in_flight(&self) -> &[InFlightTask] {
        &self.in_flight
    }

    pub fn is_in_flight(&self, task_id: &str) -> bool {
        self.in_flight.iter().any(|t| t.task_id == task_id)
    }

    pub fn is_cancelled(&self, task_id: &str) -> bool {
        self.in_flight
            .iter()
            .any(|t| t.task_id == task_id && t.cancelled)
    }

    /// Records the concrete session a worker started for an in-flight task.
    pub fn attach_session(&mut self, task_id: &str, session_id: &str) {
        if let Some(task) = self.in_flight.iter_mut().find(|t| t.task_id == task_id) {
            task.session_id = Some(session_id.to_string());
        }
    }

    /// Records a provider switch for an in-flight task (e.g. after a rate limit).
    pub fn reroute(&mut self, task_id: &str, recommendation: &ModelRecommendation) {
        if let Some(task) = self.in_flight.iter_mut().find(|t| t.task_id == task_id) {
            task.provider_id = recommendation.provider_id.clone();
            task.provider_name = recommendation.provider_name.clone();
            task.model = recommendation.model.clone();
        }
    }

    /// Releases a finished task's slot.
    pub fn finish(&mut self, task_id: &str) -> Option<InFlightTask> {
        let index = self.in_flight.iter().position(|t| t.task_id == task_id)?;
        Some(self.in_flight.remove(index))
    }

    /// True when God Mode has already supervised `session_id` at this exact pane fingerprint.
    pub fn is_manual_fingerprint_seen(&self, session_id: &str, fingerprint: &str) -> bool {
        self.supervised_fingerprints
            .get(session_id)
            .map(|seen| seen == fingerprint)
            .unwrap_or(false)
    }

    /// Records the pane fingerprint evaluated for a manual session so it is not re-evaluated
    /// until the terminal output changes.
    pub fn record_manual_fingerprint(&mut self, session_id: &str, fingerprint: &str) {
        self.supervised_fingerprints
            .insert(session_id.to_string(), fingerprint.to_string());
    }

    /// Clears a manual session's fingerprint (e.g. after sending an operator answer into tmux).
    pub fn clear_manual_fingerprint(&mut self, session_id: &str) {
        self.supervised_fingerprints.remove(session_id);
    }

    /// Removes fingerprints of sessions that are no longer running.
    pub fn prune_manual_fingerprints(&mut self, active_session_ids: &HashSet<String>) {
        self.supervised_fingerprints
            .retain(|id, _| active_session_ids.contains(id));
    }

    /// Asks the engine for launches until it goes idle, reserving a slot for each one.
    ///
    /// `running` holds every live session (manual and God Mode); in-flight God Mode tasks
    /// without a live session yet are added so they always count toward the limit.
    pub fn plan_launches(
        &mut self,
        engine: &dyn DecisionEngine,
        candidates: &[GodModeCandidate],
        providers: &[ProviderProfile],
        running: &[RunningSlot],
        now_unix: u64,
    ) -> Vec<LaunchDecision> {
        if !self.enabled {
            self.idle_reason = None;
            return Vec::new();
        }

        let mut slots: Vec<RunningSlot> = running
            .iter()
            .map(|slot| RunningSlot {
                god_mode: slot.god_mode || self.is_in_flight(&slot.task_id),
                ..slot.clone()
            })
            .collect();
        for task in &self.in_flight {
            if !slots.iter().any(|s| s.task_id == task.task_id) {
                slots.push(RunningSlot {
                    project_id: task.project_id.clone(),
                    task_id: task.task_id.clone(),
                    god_mode: true,
                });
            }
        }

        let mut launches = Vec::new();
        loop {
            let decision = engine.decide(&DecisionContext {
                candidates,
                providers,
                running: &slots,
                max_concurrent: self.max_concurrent,
                last_served_by_project: &self.last_served_by_project,
            });
            match decision {
                GodModeDecision::Launch(launch) => {
                    slots.push(RunningSlot {
                        project_id: launch.project_id.clone(),
                        task_id: launch.task_id.clone(),
                        god_mode: true,
                    });
                    self.last_served_by_project
                        .insert(launch.project_id.clone(), now_unix);
                    self.in_flight.push(InFlightTask {
                        task_id: launch.task_id.clone(),
                        project_id: launch.project_id.clone(),
                        task_title: launch.task_title.clone(),
                        provider_id: launch.recommendation.provider_id.clone(),
                        provider_name: launch.recommendation.provider_name.clone(),
                        model: launch.recommendation.model.clone(),
                        started_at_unix: now_unix,
                        session_id: None,
                        cancelled: false,
                    });
                    launches.push(launch);
                }
                GodModeDecision::Idle { reason } => {
                    self.idle_reason = if launches.is_empty() {
                        Some(reason)
                    } else {
                        None
                    };
                    break;
                }
            }
        }
        launches
    }

    pub fn snapshot(&self) -> GodModeSnapshot {
        let status = if !self.enabled {
            GodModeStatus::Off
        } else if self.idle_reason == Some(IdleReason::QuotaExhausted) {
            GodModeStatus::PausedForQuota
        } else {
            GodModeStatus::Running
        };
        GodModeSnapshot {
            status,
            enabled: self.enabled,
            max_concurrent: self.max_concurrent,
            in_flight: self.in_flight.clone(),
            idle_reason: self.idle_reason,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Attempt outcome policy
// ---------------------------------------------------------------------------------------------

/// Why a task needs a human before God Mode can continue with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NeedsInputKind {
    DecisionRequired,
    CredentialRequired,
    RetryCapReached,
    ProvidersExhausted,
}

impl NeedsInputKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::DecisionRequired => "Decision required",
            Self::CredentialRequired => "Credential required",
            Self::RetryCapReached => "Retry cap reached",
            Self::ProvidersExhausted => "All providers exhausted",
        }
    }
}

/// What a single God Mode attempt produced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttemptSignal {
    /// The agent explicitly asked for a human decision or credential.
    NeedsInput {
        kind: NeedsInputKind,
        question: String,
    },
    /// The provider hit a rate/usage limit.
    RateLimited,
    /// The planned provider ran out of quota before the session could start.
    NoQuota,
    /// The session could not be launched or crashed before verification.
    LaunchFailed { error: String },
    /// The verification gate ran (or was missing) after the session finished.
    Gate {
        verdict: GateVerdict,
        tail_output: String,
    },
}

/// Next step for a task after an attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttemptDecision {
    /// Gate green in a Git repository: the task is Done.
    MarkDone,
    /// No usable verification: hand the task to a human for review instead of closing it.
    HumanReview { reason: String },
    /// Try again (same task) within the retry cap.
    Retry,
    /// Try the next provider with remaining quota.
    SwitchProvider,
    /// Stop and ask the human.
    Escalate {
        kind: NeedsInputKind,
        reason: String,
        question: String,
    },
}

/// Pure completion rule: Done only on a passing gate in a Git repository.
pub struct GodModeOutcomePolicy;

impl GodModeOutcomePolicy {
    pub fn after_attempt(
        project_kind: ProjectKind,
        attempt: u8,
        signal: &AttemptSignal,
    ) -> AttemptDecision {
        match signal {
            AttemptSignal::NeedsInput { kind, question } => AttemptDecision::Escalate {
                kind: *kind,
                reason: format!("{} by the agent.", kind.label()),
                question: question.clone(),
            },
            AttemptSignal::RateLimited | AttemptSignal::NoQuota => AttemptDecision::SwitchProvider,
            AttemptSignal::LaunchFailed { error } => {
                Self::retry_or_escalate(attempt, &format!("Session failed: {error}"))
            }
            AttemptSignal::Gate {
                verdict,
                tail_output,
            } => match (verdict, project_kind) {
                (GateVerdict::Passed, ProjectKind::GitRepository) => AttemptDecision::MarkDone,
                (GateVerdict::Passed, ProjectKind::NonCodeWorkspace) => {
                    AttemptDecision::HumanReview {
                        reason: "Non-code workspace: God Mode never auto-completes it; review the result."
                            .to_string(),
                    }
                }
                (GateVerdict::NotConfigured, _) => AttemptDecision::HumanReview {
                    reason: "No .gate or verification command: review the result before marking it Done."
                        .to_string(),
                },
                (GateVerdict::Failed, _) => {
                    let (clean, _) = strip_ansi_and_osc(tail_output);
                    Self::retry_or_escalate(
                        attempt,
                        &format!("Verification gate failed:\n{}", clean.trim()),
                    )
                }
            },
        }
    }

    fn retry_or_escalate(attempt: u8, failure: &str) -> AttemptDecision {
        if attempt < MAX_GATE_ATTEMPTS {
            AttemptDecision::Retry
        } else {
            AttemptDecision::Escalate {
                kind: NeedsInputKind::RetryCapReached,
                reason: format!("God Mode reached {attempt} failed attempt(s)."),
                question: format!("{failure}\n\nHow should the agent proceed on the next attempt?"),
            }
        }
    }
}

/// Marker lines an unattended agent prints when it cannot continue without a human.
pub const NEEDS_INPUT_MARKER: &str = "KLEIBER_NEEDS_INPUT:";
pub const NEEDS_CREDENTIAL_MARKER: &str = "KLEIBER_NEEDS_CREDENTIAL:";

/// Detects an explicit request for human input in an agent's output (last marker wins).
pub fn detect_needs_input(output: &str) -> Option<(NeedsInputKind, String)> {
    output.lines().rev().find_map(|line| {
        let line = line.trim();
        [
            (NEEDS_CREDENTIAL_MARKER, NeedsInputKind::CredentialRequired),
            (NEEDS_INPUT_MARKER, NeedsInputKind::DecisionRequired),
        ]
        .into_iter()
        .find_map(|(marker, kind)| {
            let start = line.find(marker)?;
            let mut question = &line[start + marker.len()..];
            if line.starts_with('{') {
                // Inside a stream-json event: the question ends at the escaped newline or quote.
                question = question.split("\\n").next().unwrap_or_default();
                question = question.split('"').next().unwrap_or_default();
            }
            let question = question.trim();
            (!question.is_empty()).then(|| (kind, question.to_string()))
        })
    })
}

/// Brief appended to every God Mode session so the agent knows how to escalate.
pub fn unattended_brief_note() -> String {
    format!(
        "## God Mode (unattended run)\n\
         - Nobody is watching this session. Do not wait for interactive confirmation.\n\
         - If you need a human decision, stop and print one line: `{NEEDS_INPUT_MARKER} <your question>`.\n\
         - If you need a credential or secret, stop and print one line: `{NEEDS_CREDENTIAL_MARKER} <what you need>`.\n\
         - Finish only when the verification gate passes; follow the project's own commit conventions.\n"
    )
}

/// Live activity state of a manual (`Conductor` / `tmux`) session as seen by God Mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ManualSessionActivity {
    /// Actively working on a turn; counts toward the global concurrency limit.
    Working,
    /// Blocked on an interactive prompt or explicit question; does not starve God Mode slots.
    WaitingForInput,
    /// Sitting idle at the CLI prompt; does not starve God Mode slots.
    IdleAtPrompt,
}

impl ManualSessionActivity {
    /// Only actively working manual sessions occupy a global concurrency slot.
    pub fn occupies_concurrency_slot(self) -> bool {
        matches!(self, Self::Working)
    }
}

/// Pure assessment of a captured `tmux` pane from a manual interactive CLI session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManualPaneAssessment {
    pub activity: ManualSessionActivity,
    pub summary: String,
    pub waiting_reason: Option<String>,
    pub needs_human_decision: bool,
    pub has_agent_output: bool,
}

/// Serializable summary of an open manual (`Conductor`) session shown in the God Mode view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManualSessionRow {
    pub session_id: String,
    pub task_id: String,
    pub task_title: String,
    pub project_id: String,
    pub provider_name: String,
    pub model: String,
    pub tmux_session: String,
    pub activity: ManualSessionActivity,
    pub occupies_slot: bool,
    pub summary: String,
    pub started_at_unix: u64,
}

fn is_rule_line(line: &str) -> bool {
    !line.is_empty()
        && line.chars().all(|c| {
            matches!(
                c,
                '─' | '━' | '═' | '-' | '_' | '┄' | '┅' | '┈' | '┉' | ' ' | '\t'
            )
        })
}

fn is_chrome_or_footer_line(line: &str) -> bool {
    let lower = line.to_lowercase();
    if is_rule_line(line) {
        return true;
    }
    let chrome_markers = [
        "? for shortcuts",
        "shift+tab to cycle",
        "esc to interrupt",
        "ctrl+c to cancel",
        "ctrl+o to expand",
        "bypass permissions",
        "accept edits on",
        "plan mode on",
        "auto mode on",
        "update installed",
        "/restart to apply",
        "/clear to start fresh",
        "uncached ·",
        "shell still running",
        "shells still running",
        "esc close ·",
        "c copy path",
        "claude code v",
        "tips for getting started",
        "welcome to ",
        "type your message",
        "model:",
        "context left",
        "tokens used",
    ];
    if chrome_markers.iter().any(|m| lower.contains(m)) {
        return true;
    }
    if line.starts_with("auto · ") || line.starts_with("GPT-") || line.starts_with("gpt-") {
        return true;
    }
    if (line.starts_with('✻') || line.starts_with('*')) && lower.contains(" for ") {
        return true;
    }
    false
}

fn is_prompt_line(line: &str) -> bool {
    line == ">"
        || line.starts_with("> ")
        || line == "❯"
        || line.starts_with("❯ ")
        || line == "›"
        || line.starts_with("› ")
}

fn has_background_shell_indicator(lower: &str) -> bool {
    if lower.contains("shell still running")
        || lower.contains("shells still running")
        || lower.contains("background task")
        || lower.contains("running in background")
    {
        return true;
    }
    let tokens: Vec<&str> = lower.split_whitespace().collect();
    for i in 0..tokens.len().saturating_sub(2) {
        if tokens[i] == "·"
            && !tokens[i + 1].is_empty()
            && tokens[i + 1].chars().all(|c| c.is_ascii_digit())
            && matches!(tokens[i + 2], "shell" | "shells")
            && tokens.get(i + 3).copied() != Some("command")
        {
            return true;
        }
    }
    false
}

fn is_active_working_line(line: &str) -> bool {
    let lower = line.to_lowercase();
    if lower.contains("esc to interrupt")
        || lower.contains("ctrl+c to cancel")
        || lower.contains("working…")
        || lower.contains("thinking…")
        || lower.contains("running…")
        || lower.contains("generating…")
        || lower.contains("compacting…")
        || lower.contains("streaming…")
        || has_background_shell_indicator(&lower)
    {
        return true;
    }
    let first = line.chars().next().unwrap_or(' ');
    if matches!(
        first,
        '⠋' | '⠙' | '⠹' | '⠸' | '⠼' | '⠴' | '⠦' | '⠧' | '⠇' | '⠏'
    ) {
        return true;
    }
    if matches!(first, '✳' | '✽' | '✶' | '✢' | '·') && (line.contains('…') || line.contains("..."))
    {
        return true;
    }
    false
}

fn truncate_summary(text: &str, max_chars: usize) -> String {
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

fn line_requests_human_decision(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return false;
    }
    let lower = trimmed.to_lowercase();
    if trimmed.ends_with('?') || trimmed.contains('¿') {
        return true;
    }
    let decision_phrases = [
        "would you like me to",
        "should i ",
        "shall i ",
        "do you want me to",
        "quieres que",
        "¿quieres",
        "ready to release",
        "confirm before",
        "please confirm",
        "let me know if you want",
    ];
    decision_phrases.iter().any(|p| lower.contains(p))
}

/// Computes a deterministic fingerprint of the normalized visible tail of a `tmux` pane.
pub fn pane_fingerprint(raw_pane: &str) -> String {
    let (plain, _) = strip_ansi_and_osc(raw_pane);
    let lines: Vec<&str> = plain
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let start = lines.len().saturating_sub(24);
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for line in &lines[start..] {
        for b in line.as_bytes() {
            hash ^= u64::from(*b);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash ^= b'\n' as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// Classifies a captured `tmux` pane from Claude Code, Antigravity, or Codex so God Mode knows
/// whether the session is actively working, waiting for input, or idle at its prompt.
pub fn classify_manual_pane(raw_pane: &str) -> ManualPaneAssessment {
    let (plain, _) = strip_ansi_and_osc(raw_pane);
    let lines: Vec<&str> = plain
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.is_empty() {
        return ManualPaneAssessment {
            activity: ManualSessionActivity::Working,
            summary: "Starting session…".to_string(),
            waiting_reason: None,
            needs_human_decision: false,
            has_agent_output: false,
        };
    }

    let tail_start = lines.len().saturating_sub(40);
    let tail = &lines[tail_start..];
    let tail_text = tail.join("\n");

    if let Some((_kind, question)) = detect_needs_input(&tail_text) {
        let summary = truncate_summary(&question, 160);
        return ManualPaneAssessment {
            activity: ManualSessionActivity::WaitingForInput,
            summary: summary.clone(),
            waiting_reason: Some(summary),
            needs_human_decision: true,
            has_agent_output: true,
        };
    }

    let recent_start = tail.len().saturating_sub(12);
    let recent_text = tail[recent_start..].join("\n");
    if let Some(reason) = detect_waiting_for_input(&recent_text) {
        let meaningful = tail
            .iter()
            .rev()
            .find(|l| !is_chrome_or_footer_line(l) && !is_prompt_line(l))
            .copied()
            .unwrap_or(reason);
        return ManualPaneAssessment {
            activity: ManualSessionActivity::WaitingForInput,
            summary: truncate_summary(meaningful, 160),
            waiting_reason: Some(reason.to_string()),
            needs_human_decision: true,
            has_agent_output: true,
        };
    }

    let bottom_start = tail.len().saturating_sub(8);
    let bottom = &tail[bottom_start..];
    if bottom.iter().any(|l| is_active_working_line(l)) {
        let meaningful = tail
            .iter()
            .rev()
            .find(|l| !is_chrome_or_footer_line(l) && !is_prompt_line(l))
            .copied()
            .unwrap_or("Working…");
        return ManualPaneAssessment {
            activity: ManualSessionActivity::Working,
            summary: truncate_summary(meaningful, 160),
            waiting_reason: None,
            needs_human_decision: false,
            has_agent_output: true,
        };
    }

    let prompt_rel = bottom.iter().rposition(|l| is_prompt_line(l));
    let has_idle_footer = bottom.iter().any(|l| {
        let lower = l.to_lowercase();
        lower.contains("? for shortcuts")
            || lower.contains("shift+tab to cycle")
            || lower.contains("esc close ·")
            || l.starts_with("auto · ")
            || l.starts_with("GPT-")
            || l.starts_with("gpt-")
    });

    if prompt_rel.is_some() || has_idle_footer {
        let prompt_idx = prompt_rel
            .map(|rel| bottom_start + rel)
            .unwrap_or(tail.len());
        let above = &tail[..prompt_idx];
        let meaningful_lines: Vec<&str> = above
            .iter()
            .copied()
            .filter(|l| !is_chrome_or_footer_line(l) && !is_prompt_line(l))
            .collect();
        let has_agent_output = !meaningful_lines.is_empty();
        let summary = meaningful_lines
            .last()
            .map(|l| truncate_summary(l, 160))
            .unwrap_or_else(|| "Idle at prompt.".to_string());
        let check_from = meaningful_lines.len().saturating_sub(4);
        let decision_line = meaningful_lines[check_from..]
            .iter()
            .rev()
            .find(|l| line_requests_human_decision(l))
            .copied();
        let needs_human_decision = decision_line.is_some();
        let waiting_reason = decision_line.map(|l| truncate_summary(l, 160));
        return ManualPaneAssessment {
            activity: ManualSessionActivity::IdleAtPrompt,
            summary,
            waiting_reason,
            needs_human_decision,
            has_agent_output,
        };
    }

    let meaningful = tail
        .iter()
        .rev()
        .find(|l| !is_chrome_or_footer_line(l) && !is_prompt_line(l))
        .copied()
        .unwrap_or("Working…");
    ManualPaneAssessment {
        activity: ManualSessionActivity::Working,
        summary: truncate_summary(meaningful, 160),
        waiting_reason: None,
        needs_human_decision: false,
        has_agent_output: true,
    }
}

// ---------------------------------------------------------------------------------------------
// Human input requests
// ---------------------------------------------------------------------------------------------

/// Invariant errors for human input requests.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum InputRequestError {
    #[error("input request question cannot be empty")]
    EmptyQuestion,
    #[error("answer cannot be empty")]
    EmptyAnswer,
    #[error("input request '{0}' was already answered")]
    AlreadyAnswered(String),
}

/// A question God Mode raised for a blocked task, and the human's answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputRequest {
    pub id: String,
    pub task_id: String,
    pub project_id: String,
    pub kind: NeedsInputKind,
    pub reason: String,
    pub question: String,
    pub answer: Option<String>,
    pub created_at_unix: u64,
    pub answered_at_unix: Option<u64>,
}

impl InputRequest {
    pub fn open(
        task_id: &str,
        project_id: &str,
        kind: NeedsInputKind,
        reason: &str,
        question: &str,
        now_unix: u64,
    ) -> Result<Self, InputRequestError> {
        let question = question.trim();
        if question.is_empty() {
            return Err(InputRequestError::EmptyQuestion);
        }
        Ok(Self {
            id: format!("input-{task_id}-{now_unix}"),
            task_id: task_id.to_string(),
            project_id: project_id.to_string(),
            kind,
            reason: reason.trim().to_string(),
            question: question.to_string(),
            answer: None,
            created_at_unix: now_unix,
            answered_at_unix: None,
        })
    }

    pub fn is_open(&self) -> bool {
        self.answer.is_none()
    }

    pub fn answer(&mut self, text: &str, now_unix: u64) -> Result<(), InputRequestError> {
        if !self.is_open() {
            return Err(InputRequestError::AlreadyAnswered(self.id.clone()));
        }
        let text = text.trim();
        if text.is_empty() {
            return Err(InputRequestError::EmptyAnswer);
        }
        self.answer = Some(text.to_string());
        self.answered_at_unix = Some(now_unix);
        Ok(())
    }

    /// Blocker text stored on the task while the request is open.
    pub fn blocker_text(&self) -> String {
        format!("Needs input ({}): {}", self.kind.label(), self.question)
    }
}

/// Renders every answered request of a task as context for its next session.
pub fn render_operator_answers(requests: &[InputRequest]) -> Option<String> {
    let mut answered: Vec<&InputRequest> = requests.iter().filter(|r| r.answer.is_some()).collect();
    if answered.is_empty() {
        return None;
    }
    answered.sort_by_key(|r| r.created_at_unix);
    let mut out = String::from("Answers from the operator to earlier God Mode questions:\n");
    for request in answered {
        out.push_str(&format!(
            "- Q ({}): {}\n  A: {}\n",
            request.kind.label(),
            request.question,
            request.answer.as_deref().unwrap_or_default()
        ));
    }
    Some(out)
}

// ---------------------------------------------------------------------------------------------
// Audit
// ---------------------------------------------------------------------------------------------

/// Kind of auditable God Mode event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuditEventKind {
    Enabled,
    Disabled,
    StopAll,
    Decision,
    Idle,
    Attempt,
    Outcome,
    Escalated,
    Answered,
    Interrupted,
}

/// One line of the append-only God Mode audit trail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GodModeAuditEvent {
    pub timestamp_unix: u64,
    pub kind: AuditEventKind,
    pub task_id: Option<String>,
    pub project_id: Option<String>,
    pub session_id: Option<String>,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub reason: String,
    pub outcome: Option<String>,
}

impl GodModeAuditEvent {
    pub fn global(kind: AuditEventKind, reason: &str, now_unix: u64) -> Self {
        Self {
            timestamp_unix: now_unix,
            kind,
            task_id: None,
            project_id: None,
            session_id: None,
            provider_id: None,
            model: None,
            reason: reason.to_string(),
            outcome: None,
        }
    }

    pub fn for_task(
        kind: AuditEventKind,
        task_id: &str,
        project_id: &str,
        reason: &str,
        now_unix: u64,
    ) -> Self {
        Self {
            task_id: Some(task_id.to_string()),
            project_id: Some(project_id.to_string()),
            ..Self::global(kind, reason, now_unix)
        }
    }

    pub fn decision(launch: &LaunchDecision, now_unix: u64) -> Self {
        Self {
            provider_id: Some(launch.recommendation.provider_id.clone()),
            model: Some(launch.recommendation.model.clone()),
            ..Self::for_task(
                AuditEventKind::Decision,
                &launch.task_id,
                &launch.project_id,
                &launch.reason,
                now_unix,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::ProjectPhase;
    use crate::domain::routing::ProviderProfile;
    use crate::domain::task::{KanbanStatus, NewTaskInput};

    fn project(id: &str, kind: ProjectKind) -> Project {
        Project::new(
            id,
            id,
            format!("~/Projects/{id}"),
            kind,
            ProjectPhase::Active,
        )
        .unwrap()
    }

    fn task(id: &str, project_id: &str, priority: TaskPriority) -> NewTaskInput {
        NewTaskInput {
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
        }
    }

    fn candidate(
        id: &str,
        project_id: &str,
        priority: TaskPriority,
        age: usize,
    ) -> GodModeCandidate {
        GodModeCandidate {
            task_id: id.into(),
            project_id: project_id.into(),
            title: format!("Task {id}"),
            priority,
            complexity: TaskComplexity::Standard,
            age_rank: age,
        }
    }

    fn slot(project_id: &str, task_id: &str, god_mode: bool) -> RunningSlot {
        RunningSlot {
            project_id: project_id.into(),
            task_id: task_id.into(),
            god_mode,
        }
    }

    struct FakeClock(u64);
    impl FakeClock {
        fn tick(&mut self) -> u64 {
            self.0 += 10;
            self.0
        }
    }

    #[test]
    fn eligibility_keeps_only_ready_unblocked_tasks_of_opted_in_projects() {
        let projects = vec![
            project("p1", ProjectKind::GitRepository),
            project("p2", ProjectKind::GitRepository),
        ];
        let mut blocked = task("blocked", "p1", TaskPriority::High);
        blocked.blocked_by = Some("Need API key".into());
        let mut in_progress = task("wip", "p1", TaskPriority::High);
        in_progress.status = KanbanStatus::InProgress;
        let mut backlog = task("later", "p1", TaskPriority::High);
        backlog.status = KanbanStatus::Backlog;
        let mut done = task("base", "p1", TaskPriority::Low);
        done.status = KanbanStatus::Done;
        done.external_code = Some("F1".into());
        let mut depends_done = task("child", "p1", TaskPriority::Low);
        depends_done.depends_on = vec!["F1".into()];
        let mut depends_open = task("orphan", "p1", TaskPriority::Low);
        depends_open.depends_on = vec!["missing".into()];

        let tasks: Vec<Task> = vec![
            task("ready", "p1", TaskPriority::Medium),
            blocked,
            in_progress,
            backlog,
            done,
            depends_done,
            depends_open,
            task("excluded", "p2", TaskPriority::High),
            task("unknown-project", "p9", TaskPriority::High),
        ]
        .into_iter()
        .map(|i| Task::new(i).unwrap())
        .collect();

        let excluded = HashSet::from(["p2".to_string()]);
        let ids: Vec<(String, usize)> =
            GodModeEligibility::candidates(&projects, &tasks, &excluded)
                .into_iter()
                .map(|c| (c.task_id, c.age_rank))
                .collect();
        assert_eq!(
            ids,
            vec![("ready".to_string(), 0), ("child".to_string(), 5)]
        );
    }

    #[test]
    fn eligibility_resolves_dependencies_only_within_the_same_project() {
        let projects = vec![
            project("a", ProjectKind::GitRepository),
            project("b", ProjectKind::GitRepository),
        ];
        let mut setup_a = task("a-setup", "a", TaskPriority::High);
        setup_a.external_code = Some("setup".into());
        setup_a.status = KanbanStatus::Backlog;
        let mut setup_b = task("b-setup", "b", TaskPriority::High);
        setup_b.external_code = Some("setup".into());
        setup_b.status = KanbanStatus::Done;
        let mut by_code = task("by-code", "a", TaskPriority::High);
        by_code.depends_on = vec!["setup".into()];
        let mut by_local_id = task("by-local-id", "a", TaskPriority::High);
        by_local_id.depends_on = vec!["a-setup".into()];
        let mut by_foreign_id = task("by-foreign-id", "a", TaskPriority::High);
        by_foreign_id.depends_on = vec!["b-setup".into()];
        let mut tasks: Vec<_> = vec![
            setup_a.clone(),
            setup_b,
            by_code,
            by_local_id,
            by_foreign_id,
            task("ready", "a", TaskPriority::Low),
        ]
        .into_iter()
        .map(|input| Task::new(input).unwrap())
        .collect();

        let candidates = |tasks: &[Task]| {
            GodModeEligibility::candidates(&projects, tasks, &HashSet::new())
                .into_iter()
                .map(|c| (c.task_id, c.age_rank))
                .collect::<Vec<_>>()
        };
        assert_eq!(candidates(&tasks), vec![("ready".into(), 5)]);

        setup_a.status = KanbanStatus::Done;
        tasks[0] = Task::new(setup_a).unwrap();
        assert_eq!(
            candidates(&tasks),
            vec![
                ("by-code".into(), 2),
                ("by-local-id".into(), 3),
                ("ready".into(), 5)
            ]
        );
    }

    #[test]
    fn engine_orders_by_priority_then_fair_project_spread_then_age() {
        let providers = ProviderProfile::default_reference_profiles();
        let served = HashMap::from([("p1".to_string(), 50u64)]);
        let candidates = vec![
            candidate("old-low", "p1", TaskPriority::Low, 0),
            candidate("p1-high-old", "p1", TaskPriority::High, 1),
            candidate("p2-high-new", "p2", TaskPriority::High, 2),
            candidate("p3-high-newest", "p3", TaskPriority::High, 3),
        ];
        let engine = DeterministicDecisionEngine;

        // p2 and p3 were never served; p2's task is older.
        let GodModeDecision::Launch(first) = engine.decide(&DecisionContext {
            candidates: &candidates,
            providers: &providers,
            running: &[],
            max_concurrent: 4,
            last_served_by_project: &served,
        }) else {
            panic!("expected a launch");
        };
        assert_eq!(first.task_id, "p2-high-new");
        assert!(first.reason.contains("High"));
        assert_eq!(first.recommendation.provider_id, "claude-personal");

        // A project already busy with a manual session ranks behind idle projects.
        let GodModeDecision::Launch(second) = engine.decide(&DecisionContext {
            candidates: &candidates,
            providers: &providers,
            running: &[slot("p3", "manual", false)],
            max_concurrent: 4,
            last_served_by_project: &HashMap::new(),
        }) else {
            panic!("expected a launch");
        };
        assert_eq!(second.task_id, "p1-high-old");
    }

    #[test]
    fn engine_respects_capacity_one_god_mode_session_per_project_and_quota() {
        let providers = ProviderProfile::default_reference_profiles();
        let candidates = vec![
            candidate("a", "p1", TaskPriority::High, 0),
            candidate("b", "p1", TaskPriority::Medium, 1),
        ];
        let engine = DeterministicDecisionEngine;

        let at_capacity = engine.decide(&DecisionContext {
            candidates: &candidates,
            providers: &providers,
            running: &[slot("p9", "x", false), slot("p8", "y", false)],
            max_concurrent: 2,
            last_served_by_project: &HashMap::new(),
        });
        assert_eq!(
            at_capacity,
            GodModeDecision::Idle {
                reason: IdleReason::AtCapacity
            }
        );

        let busy = engine.decide(&DecisionContext {
            candidates: &candidates,
            providers: &providers,
            running: &[slot("p1", "z", true)],
            max_concurrent: 4,
            last_served_by_project: &HashMap::new(),
        });
        assert_eq!(
            busy,
            GodModeDecision::Idle {
                reason: IdleReason::EligibleProjectsBusy
            }
        );

        // A manual session in the project does not block the single God Mode slot.
        let GodModeDecision::Launch(next) = engine.decide(&DecisionContext {
            candidates: &candidates,
            providers: &providers,
            running: &[slot("p1", "a", false)],
            max_concurrent: 4,
            last_served_by_project: &HashMap::new(),
        }) else {
            panic!("expected launch");
        };
        assert_eq!(next.task_id, "b");

        let none = engine.decide(&DecisionContext {
            candidates: &[],
            providers: &providers,
            running: &[],
            max_concurrent: 2,
            last_served_by_project: &HashMap::new(),
        });
        assert_eq!(
            none,
            GodModeDecision::Idle {
                reason: IdleReason::NoEligibleTasks
            }
        );

        let mut exhausted = providers.clone();
        for p in &mut exhausted {
            p.available_quota_pct = 0;
        }
        let paused = engine.decide(&DecisionContext {
            candidates: &candidates,
            providers: &exhausted,
            running: &[],
            max_concurrent: 2,
            last_served_by_project: &HashMap::new(),
        });
        assert_eq!(
            paused,
            GodModeDecision::Idle {
                reason: IdleReason::QuotaExhausted
            }
        );
        for reason in [
            IdleReason::AtCapacity,
            IdleReason::NoEligibleTasks,
            IdleReason::EligibleProjectsBusy,
            IdleReason::QuotaExhausted,
        ] {
            assert!(!reason.describe().is_empty());
        }
    }

    #[test]
    fn scheduler_starts_off_and_never_exceeds_the_global_limit() {
        let mut clock = FakeClock(1_000);
        let providers = ProviderProfile::default_reference_profiles();
        let candidates = vec![
            candidate("a1", "pa", TaskPriority::High, 0),
            candidate("a2", "pa", TaskPriority::High, 1),
            candidate("b1", "pb", TaskPriority::Medium, 2),
            candidate("c1", "pc", TaskPriority::Low, 3),
        ];
        let engine = DeterministicDecisionEngine;
        let mut state = GodModeState::default();
        assert_eq!(state.max_concurrent(), 2);
        assert_eq!(state.snapshot().status, GodModeStatus::Off);

        // Off: nothing launches.
        assert!(state
            .plan_launches(&engine, &candidates, &providers, &[], clock.tick())
            .is_empty());

        state.turn_on();
        assert!(state.is_enabled());
        // A manual session already uses one of the two slots.
        let manual = vec![slot("pz", "manual-task", false)];
        let first = state.plan_launches(&engine, &candidates, &providers, &manual, clock.tick());
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].task_id, "a1");
        assert_eq!(state.snapshot().idle_reason, None);

        // Next tick: still at capacity (manual + a1 in flight even without a session record).
        let none = state.plan_launches(&engine, &candidates, &providers, &manual, clock.tick());
        assert!(none.is_empty());
        assert_eq!(state.snapshot().idle_reason, Some(IdleReason::AtCapacity));

        // Manual session ends: one slot frees, but pa already has a God Mode session.
        let second = state.plan_launches(&engine, &candidates, &providers, &[], clock.tick());
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].task_id, "b1");
        assert_eq!(state.in_flight().len(), 2);

        // Finishing a1 starts the next eligible task without user action.
        assert_eq!(state.finish("a1").unwrap().task_id, "a1");
        assert!(state.finish("a1").is_none());
        let remaining: Vec<GodModeCandidate> = candidates
            .iter()
            .filter(|c| c.task_id != "a1" && c.task_id != "b1")
            .cloned()
            .collect();
        let running = vec![slot("pb", "b1", false)];
        let third = state.plan_launches(&engine, &remaining, &providers, &running, clock.tick());
        assert_eq!(third.len(), 1);
        assert_eq!(third[0].task_id, "a2");
        assert!(state.in_flight().len() <= state.max_concurrent());
    }

    #[test]
    fn scheduler_reports_quota_pause_and_supports_stop_all_and_limits() {
        let providers = ProviderProfile::default_reference_profiles();
        let candidates = vec![candidate("a1", "pa", TaskPriority::High, 0)];
        let engine = DeterministicDecisionEngine;
        let mut state = GodModeState::new(0);
        assert_eq!(state.max_concurrent(), 1);
        state.set_max_concurrent(99);
        assert_eq!(state.max_concurrent(), MAX_CONCURRENT_SESSIONS_CAP);
        state.set_max_concurrent(2);
        state.turn_on();

        let mut exhausted = providers.clone();
        for p in &mut exhausted {
            p.available_quota_pct = 0;
        }
        assert!(state
            .plan_launches(&engine, &candidates, &exhausted, &[], 10)
            .is_empty());
        assert_eq!(state.snapshot().status, GodModeStatus::PausedForQuota);
        assert_eq!(
            state.snapshot().headline(),
            "God Mode: Paused (quota exhausted)"
        );

        // Quota returns: the scheduler resumes on its own.
        let launched = state.plan_launches(&engine, &candidates, &providers, &[], 20);
        assert_eq!(launched.len(), 1);
        assert_eq!(state.snapshot().status, GodModeStatus::Running);
        assert_eq!(
            state.snapshot().headline(),
            "God Mode: On (1 running, limit 2)"
        );
        state.attach_session("a1", "sess-1");
        state.attach_session("ghost", "sess-x");
        let rerouted = RoutingPolicy::recommend(TaskComplexity::Deep, &providers).unwrap();
        state.reroute("a1", &rerouted);
        state.reroute("ghost", &rerouted);
        assert_eq!(state.in_flight()[0].session_id.as_deref(), Some("sess-1"));
        assert_eq!(state.in_flight()[0].model, rerouted.model);
        assert!(!state.is_cancelled("a1"));

        let stopped = state.stop_all();
        assert_eq!(stopped.len(), 1);
        assert!(stopped[0].cancelled);
        assert!(state.is_cancelled("a1"));
        assert!(!state.is_enabled());
        assert_eq!(state.snapshot().status, GodModeStatus::Off);
        assert_eq!(state.snapshot().headline(), "God Mode: Off");
        assert!(state
            .plan_launches(&engine, &candidates, &providers, &[], 30)
            .is_empty());

        state.turn_on();
        state.turn_off();
        assert!(!state.is_enabled());
    }

    #[test]
    fn outcome_policy_only_marks_done_on_green_gate_in_git_repositories() {
        let gate = |verdict| AttemptSignal::Gate {
            verdict,
            tail_output: "  lint failure  ".into(),
        };
        assert_eq!(
            GodModeOutcomePolicy::after_attempt(
                ProjectKind::GitRepository,
                1,
                &gate(GateVerdict::Passed)
            ),
            AttemptDecision::MarkDone
        );
        assert!(matches!(
            GodModeOutcomePolicy::after_attempt(
                ProjectKind::NonCodeWorkspace,
                1,
                &gate(GateVerdict::Passed)
            ),
            AttemptDecision::HumanReview { .. }
        ));
        assert!(matches!(
            GodModeOutcomePolicy::after_attempt(
                ProjectKind::GitRepository,
                1,
                &gate(GateVerdict::NotConfigured)
            ),
            AttemptDecision::HumanReview { .. }
        ));
        assert_eq!(
            GodModeOutcomePolicy::after_attempt(
                ProjectKind::GitRepository,
                1,
                &gate(GateVerdict::Failed)
            ),
            AttemptDecision::Retry
        );
        let AttemptDecision::Escalate {
            kind,
            question,
            reason,
        } = GodModeOutcomePolicy::after_attempt(
            ProjectKind::GitRepository,
            MAX_GATE_ATTEMPTS,
            &gate(GateVerdict::Failed),
        )
        else {
            panic!("expected escalation at the retry cap");
        };
        assert_eq!(kind, NeedsInputKind::RetryCapReached);
        assert!(question.contains("lint failure"));
        assert!(reason.contains("failed attempt"));
    }

    #[test]
    fn outcome_policy_escalates_agent_questions_and_switches_on_rate_limits() {
        assert_eq!(
            GodModeOutcomePolicy::after_attempt(
                ProjectKind::GitRepository,
                1,
                &AttemptSignal::RateLimited
            ),
            AttemptDecision::SwitchProvider
        );
        assert_eq!(
            GodModeOutcomePolicy::after_attempt(
                ProjectKind::GitRepository,
                1,
                &AttemptSignal::LaunchFailed {
                    error: "spawn failed".into()
                }
            ),
            AttemptDecision::Retry
        );
        assert!(matches!(
            GodModeOutcomePolicy::after_attempt(
                ProjectKind::GitRepository,
                MAX_GATE_ATTEMPTS,
                &AttemptSignal::LaunchFailed {
                    error: "spawn failed".into()
                }
            ),
            AttemptDecision::Escalate {
                kind: NeedsInputKind::RetryCapReached,
                ..
            }
        ));
        let AttemptDecision::Escalate { kind, question, .. } = GodModeOutcomePolicy::after_attempt(
            ProjectKind::GitRepository,
            1,
            &AttemptSignal::NeedsInput {
                kind: NeedsInputKind::CredentialRequired,
                question: "Stripe test key?".into(),
            },
        ) else {
            panic!("expected escalation");
        };
        assert_eq!(kind, NeedsInputKind::CredentialRequired);
        assert_eq!(question, "Stripe test key?");
    }

    #[test]
    fn detects_explicit_needs_input_markers_only() {
        assert_eq!(detect_needs_input("All tests pass.\nDone."), None);
        assert_eq!(detect_needs_input("KLEIBER_NEEDS_INPUT:   "), None);
        assert_eq!(
            detect_needs_input("working...\nKLEIBER_NEEDS_INPUT: Use Postgres or SQLite?\n"),
            Some((
                NeedsInputKind::DecisionRequired,
                "Use Postgres or SQLite?".to_string()
            ))
        );
        assert_eq!(
            detect_needs_input(
                r#"{"type":"result","result":"Blocked.\nKLEIBER_NEEDS_CREDENTIAL: OPENAI_API_KEY"}"#
            ),
            Some((
                NeedsInputKind::CredentialRequired,
                "OPENAI_API_KEY".to_string()
            ))
        );
        let brief = unattended_brief_note();
        assert!(brief.contains(NEEDS_INPUT_MARKER));
        assert!(brief.contains(NEEDS_CREDENTIAL_MARKER));
    }

    #[test]
    fn input_requests_enforce_invariants_and_render_answers_for_the_next_session() {
        assert_eq!(
            InputRequest::open("t1", "p1", NeedsInputKind::DecisionRequired, "r", "  ", 1),
            Err(InputRequestError::EmptyQuestion)
        );
        let mut request = InputRequest::open(
            "t1",
            "p1",
            NeedsInputKind::DecisionRequired,
            " Decision required by the agent. ",
            " Postgres or SQLite? ",
            100,
        )
        .unwrap();
        assert_eq!(request.id, "input-t1-100");
        assert!(request.is_open());
        assert_eq!(
            request.blocker_text(),
            "Needs input (Decision required): Postgres or SQLite?"
        );
        assert_eq!(render_operator_answers(&[request.clone()]), None);

        assert_eq!(
            request.answer("  ", 110),
            Err(InputRequestError::EmptyAnswer)
        );
        request.answer(" SQLite ", 120).unwrap();
        assert!(!request.is_open());
        assert_eq!(request.answered_at_unix, Some(120));
        assert_eq!(
            request.answer("again", 130),
            Err(InputRequestError::AlreadyAnswered("input-t1-100".into()))
        );

        let mut older = InputRequest::open(
            "t1",
            "p1",
            NeedsInputKind::CredentialRequired,
            "r",
            "API key?",
            50,
        )
        .unwrap();
        older
            .answer("Stored in the keychain as KLEIBER_KEY", 60)
            .unwrap();
        let rendered = render_operator_answers(&[request, older]).unwrap();
        let api = rendered.find("API key?").unwrap();
        let db = rendered.find("Postgres or SQLite?").unwrap();
        assert!(api < db, "answers are rendered oldest first");
        assert!(rendered.contains("A: SQLite"));
        for kind in [
            NeedsInputKind::DecisionRequired,
            NeedsInputKind::CredentialRequired,
            NeedsInputKind::RetryCapReached,
            NeedsInputKind::ProvidersExhausted,
        ] {
            assert!(!kind.label().is_empty());
        }
    }

    #[test]
    fn audit_events_capture_task_provider_and_reason() {
        let providers = ProviderProfile::default_reference_profiles();
        let launch = LaunchDecision {
            task_id: "t1".into(),
            project_id: "p1".into(),
            task_title: "Task".into(),
            recommendation: RoutingPolicy::recommend(TaskComplexity::Light, &providers).unwrap(),
            reason: "High priority".into(),
        };
        let event = GodModeAuditEvent::decision(&launch, 42);
        assert_eq!(event.kind, AuditEventKind::Decision);
        assert_eq!(event.task_id.as_deref(), Some("t1"));
        assert_eq!(event.provider_id.as_deref(), Some("claude-personal"));
        assert_eq!(event.timestamp_unix, 42);
        let json = serde_json::to_string(&event).unwrap();
        assert!(json.contains("\"kind\":\"decision\""));

        let global = GodModeAuditEvent::global(AuditEventKind::StopAll, "kill switch", 7);
        assert!(global.task_id.is_none());
        assert_eq!(global.reason, "kill switch");
    }

    #[test]
    fn classifies_idle_prompts_across_claude_antigravity_and_codex() {
        let claude = "\
All unit tests pass and sh .gate exited 0.
✻ Crunched for 1m 12s
──────────────────────────────────────────
❯ 
──────────────────────────────────────────
  shift+tab to cycle";
        let assessed = classify_manual_pane(claude);
        assert_eq!(assessed.activity, ManualSessionActivity::IdleAtPrompt);
        assert!(!assessed.activity.occupies_concurrency_slot());
        assert!(assessed.has_agent_output);
        assert!(!assessed.needs_human_decision);
        assert!(assessed.summary.contains("sh .gate exited 0"));

        let agy = "\
Release v0.1.27 is live on GitHub.
──────────────────────────────────────────
> 
──────────────────────────────────────────
? for shortcuts    auto · Gemini 4 Neon · high";
        let assessed = classify_manual_pane(agy);
        assert_eq!(assessed.activity, ManualSessionActivity::IdleAtPrompt);
        assert!(assessed.has_agent_output);
        assert!(!assessed.needs_human_decision);
        assert!(assessed.summary.contains("Release v0.1.27"));

        let codex = "\
Updated the documentation and tests.
Should I cut a release tag now?
──────────────────────────────────────────
› 
──────────────────────────────────────────
GPT-5 · ~/project";
        let assessed = classify_manual_pane(codex);
        assert_eq!(assessed.activity, ManualSessionActivity::IdleAtPrompt);
        assert!(assessed.has_agent_output);
        assert!(assessed.needs_human_decision);
        assert_eq!(
            assessed.waiting_reason.as_deref(),
            Some("Should I cut a release tag now?")
        );
    }

    #[test]
    fn classifies_working_waiting_and_empty_manual_panes() {
        let empty = classify_manual_pane("   \n\n  ");
        assert_eq!(empty.activity, ManualSessionActivity::Working);
        assert!(empty.activity.occupies_concurrency_slot());
        assert!(!empty.has_agent_output);

        let working = "Running cargo test...\n⠋ Compiling kleiber (esc to interrupt)";
        let assessed = classify_manual_pane(working);
        assert_eq!(assessed.activity, ManualSessionActivity::Working);
        assert!(assessed.activity.occupies_concurrency_slot());

        let approval = "Edited src/lib.rs\nDo you want to proceed?\n1. Yes\n2. Allow once";
        let assessed = classify_manual_pane(approval);
        assert_eq!(assessed.activity, ManualSessionActivity::WaitingForInput);
        assert!(!assessed.activity.occupies_concurrency_slot());
        assert!(assessed.needs_human_decision);

        let explicit = "Finished analysis.\nKLEIBER_NEEDS_INPUT: Should we deploy to staging?";
        let assessed = classify_manual_pane(explicit);
        assert_eq!(assessed.activity, ManualSessionActivity::WaitingForInput);
        assert_eq!(
            assessed.waiting_reason.as_deref(),
            Some("Should we deploy to staging?")
        );

        let welcome_only = "Claude Code v1.0\nTips for getting started\n──────────\n❯ \n──────────";
        let assessed = classify_manual_pane(welcome_only);
        assert_eq!(assessed.activity, ManualSessionActivity::IdleAtPrompt);
        assert!(!assessed.has_agent_output);

        // Background shell still running in Claude Code must count as Working and filter status chrome.
        let bg_shell = "\
Ran 1 shell command
Pushed to main and waiting for CI to turn green.
* Baked for 6m 27s · done 4:51 PM · 1 shell still running
✓ Update installed · /restart to apply
──────────────────────────────────────────
❯ 
──────────────────────────────────────────
▸▸ auto mode on · 1 shell";
        let assessed = classify_manual_pane(bg_shell);
        assert_eq!(assessed.activity, ManualSessionActivity::Working);
        assert!(assessed.activity.occupies_concurrency_slot());
        assert_eq!(
            assessed.summary,
            "Pushed to main and waiting for CI to turn green."
        );

        // Footer-only background shell count also classifies as Working.
        let footer_shell = "\
Waiting on deploy job.
──────────────────────────────────────────
❯ 
──────────────────────────────────────────
▸▸ auto mode on · 2 shells";
        let assessed = classify_manual_pane(footer_shell);
        assert_eq!(assessed.activity, ManualSessionActivity::Working);

        // Completed turn with update/cache banners is IdleAtPrompt and ignores banner chrome in summary.
        let idle_with_chrome = "\
Ran 1 shell command
All fixes are committed and pushed.
~82k uncached · /clear to start fresh · ✓ Update installed · /restart to apply
──────────────────────────────────────────
❯ 
──────────────────────────────────────────
  shift+tab to cycle";
        let assessed = classify_manual_pane(idle_with_chrome);
        assert_eq!(assessed.activity, ManualSessionActivity::IdleAtPrompt);
        assert_eq!(assessed.summary, "All fixes are committed and pushed.");
    }

    #[test]
    fn pane_fingerprint_is_deterministic_and_ignores_ansi_escapes() {
        let plain = "Done.\n❯ \n";
        let colored = "\x1b[32mDone.\x1b[0m\n❯ \n";
        assert_eq!(pane_fingerprint(plain), pane_fingerprint(colored));
        assert_ne!(pane_fingerprint(plain), pane_fingerprint("Changed.\n❯ \n"));

        let mut state = GodModeState::new(2);
        assert!(!state.is_manual_fingerprint_seen("s1", "abc"));
        state.record_manual_fingerprint("s1", "abc");
        assert!(state.is_manual_fingerprint_seen("s1", "abc"));
        assert!(!state.is_manual_fingerprint_seen("s1", "def"));
        let keep: HashSet<String> = ["s1".to_string()].into_iter().collect();
        state.prune_manual_fingerprints(&keep);
        assert!(state.is_manual_fingerprint_seen("s1", "abc"));
        state.clear_manual_fingerprint("s1");
        assert!(!state.is_manual_fingerprint_seen("s1", "abc"));
    }

    #[test]
    fn strips_ansi_escapes_from_failed_gate_escalation_question() {
        let decision = GodModeOutcomePolicy::after_attempt(
            ProjectKind::GitRepository,
            MAX_GATE_ATTEMPTS,
            &AttemptSignal::Gate {
                verdict: GateVerdict::Failed,
                tail_output: "\x1b[41mERROR\x1b[0m build failed".into(),
            },
        );
        let AttemptDecision::Escalate { question, .. } = decision else {
            panic!("expected escalation");
        };
        assert!(question.contains("ERROR build failed"));
        assert!(!question.contains("\x1b["));
    }
}
