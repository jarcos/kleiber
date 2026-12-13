use serde::{Deserialize, Serialize};

/// Objective verdict from executing a project's deterministic verification gate (`.gate` / `.puerta`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GateVerdict {
    Passed,
    Failed,
    NotConfigured,
}

/// Structured result returned after running a project verification gate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateEvaluation {
    pub verdict: GateVerdict,
    pub command: Option<String>,
    pub exit_code: Option<i32>,
    pub tail_output: String,
}

/// Pure policy translating raw process exit code and output into an objective verdict.
pub struct GatePolicy;

impl GatePolicy {
    /// Resolves the command declared by a gate file (`.gate` or legacy `.puerta`).
    ///
    /// A file holding exactly one command line (comments allowed) names the command to run.
    /// A shebang script or a file with several commands is itself the gate and runs in full.
    pub fn command_from_file(file_name: &str, content: &str) -> String {
        let whole_file = format!("sh {file_name}");
        if content.trim_start().starts_with("#!") {
            return whole_file;
        }
        let mut commands = content
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'));
        match (commands.next(), commands.next()) {
            (Some(single), None) => single.to_string(),
            _ => whole_file,
        }
    }

    pub fn evaluate(
        command: Option<String>,
        exit_code: Option<i32>,
        output: &str,
    ) -> GateEvaluation {
        let Some(cmd) = command else {
            return GateEvaluation {
                verdict: GateVerdict::NotConfigured,
                command: None,
                exit_code: None,
                tail_output: "No .gate or verification command configured for this project."
                    .to_string(),
            };
        };

        let tail_lines: Vec<&str> = output
            .lines()
            .rev()
            .take(15)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let tail_output = tail_lines.join("\n");

        let verdict = match exit_code {
            Some(0) => GateVerdict::Passed,
            _ => GateVerdict::Failed,
        };

        GateEvaluation {
            verdict,
            command: Some(cmd),
            exit_code,
            tail_output,
        }
    }
}

/// How strictly a finished session must be verified before its task may close.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompletionRule {
    /// Manual flow: a missing gate still closes the task (legacy behaviour).
    AllowUnverified,
    /// God Mode: only a passing gate in a Git repository closes the task.
    RequireVerifiedGate,
}

/// What to do with a task after its gate evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompletionVerdict {
    Close,
    HumanReview,
    KeepOpen,
}

impl CompletionRule {
    pub fn judge(self, verdict: GateVerdict, is_git_repository: bool) -> CompletionVerdict {
        match (self, verdict) {
            (_, GateVerdict::Failed) => CompletionVerdict::KeepOpen,
            (Self::AllowUnverified, _) => CompletionVerdict::Close,
            (Self::RequireVerifiedGate, GateVerdict::Passed) if is_git_repository => {
                CompletionVerdict::Close
            }
            (Self::RequireVerifiedGate, _) => CompletionVerdict::HumanReview,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gate_files_with_a_script_body_run_the_whole_file() {
        // One command line (comments allowed): Kleiber runs that command.
        assert_eq!(
            GatePolicy::command_from_file(".gate", "# comment\nsh scripts/gate.sh\n"),
            "sh scripts/gate.sh"
        );
        // Shebang scripts and multi-command scripts must run in full, never just their first line.
        assert_eq!(
            GatePolicy::command_from_file(".gate", "#!/bin/sh\nset -eu\nnpm test\n"),
            "sh .gate"
        );
        assert_eq!(
            GatePolicy::command_from_file(".puerta", "set -eu\nnpm test\n"),
            "sh .puerta"
        );
        assert_eq!(
            GatePolicy::command_from_file(".gate", "#!/usr/bin/env sh\n"),
            "sh .gate"
        );
        assert_eq!(
            GatePolicy::command_from_file(".gate", "\n# only comments\n"),
            "sh .gate"
        );
    }

    #[test]
    fn completion_rule_requires_a_green_gate_in_git_repositories_for_god_mode() {
        use CompletionVerdict::*;
        let lenient = CompletionRule::AllowUnverified;
        assert_eq!(lenient.judge(GateVerdict::Passed, false), Close);
        assert_eq!(lenient.judge(GateVerdict::NotConfigured, true), Close);
        assert_eq!(lenient.judge(GateVerdict::Failed, true), KeepOpen);

        let strict = CompletionRule::RequireVerifiedGate;
        assert_eq!(strict.judge(GateVerdict::Passed, true), Close);
        assert_eq!(strict.judge(GateVerdict::Passed, false), HumanReview);
        assert_eq!(strict.judge(GateVerdict::NotConfigured, true), HumanReview);
        assert_eq!(strict.judge(GateVerdict::Failed, true), KeepOpen);
    }

    #[test]
    fn evaluates_passed_failed_and_unconfigured_gates() {
        let missing = GatePolicy::evaluate(None, None, "");
        assert_eq!(missing.verdict, GateVerdict::NotConfigured);

        let ok = GatePolicy::evaluate(
            Some("sh .gate".into()),
            Some(0),
            "line1\n=== GATE GREEN ===",
        );
        assert_eq!(ok.verdict, GateVerdict::Passed);
        assert!(ok.tail_output.contains("GATE GREEN"));

        let fail = GatePolicy::evaluate(Some("sh .gate".into()), Some(1), "test failed");
        assert_eq!(fail.verdict, GateVerdict::Failed);
        assert_eq!(fail.exit_code, Some(1));
    }
}
