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

#[cfg(test)]
mod tests {
    use super::*;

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
