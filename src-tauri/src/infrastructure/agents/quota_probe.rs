use std::sync::Arc;

use crate::application::ports::{AgentCommandSpec, QuotaProbe};
use crate::domain::quota::{parse_agy_usage_json, QuotaReading};
use crate::domain::routing::{ProviderKind, ProviderProfile};
use crate::infrastructure::agents::executor::{ProcessExecutor, SystemProcessExecutor};

/// Infrastructure adapter probing documented CLI usage endpoints (such as `agy usage --json`).
pub struct CliQuotaProbe {
    executor: Arc<dyn ProcessExecutor>,
}

impl CliQuotaProbe {
    pub fn system() -> Self {
        Self::with_executor(Arc::new(SystemProcessExecutor))
    }

    pub fn with_executor(executor: Arc<dyn ProcessExecutor>) -> Self {
        Self { executor }
    }
}

impl QuotaProbe for CliQuotaProbe {
    fn probe_provider(
        &self,
        profile: &ProviderProfile,
        binary: Option<&str>,
        _config_dir: Option<&str>,
    ) -> Result<Option<QuotaReading>, String> {
        match profile.kind {
            ProviderKind::AgyCli => {
                let program = binary.unwrap_or("agy").to_string();
                let spec = AgentCommandSpec {
                    program: program.clone(),
                    args: vec!["usage".to_string(), "--json".to_string()],
                    env: vec![],
                    working_dir: ".".to_string(),
                    command_preview: format!("{program} usage --json"),
                };
                let out = self.executor.execute(&spec)?;
                if out.exit_code != 0 {
                    return Err(format!(
                        "agy usage failed ({}): {}",
                        out.exit_code,
                        out.stderr.trim()
                    ));
                }
                parse_agy_usage_json(&out.stdout).map(Some)
            }
            _ => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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

    #[test]
    fn probes_agy_usage_json_and_skips_providers_without_usage_cli() {
        let sample = r#"{"command":{"data":{"groups":[{"name":"Gemini Models","buckets":[{"window":"5h","remaining_fraction":0.46,"reset_time":"2026-12-08T01:02:55Z"},{"window":"weekly","remaining_fraction":0.56,"reset_time":"2026-12-13T10:59:28Z"}]}]}}}"#;
        let probe = CliQuotaProbe::with_executor(Arc::new(StubExec {
            exit_code: 0,
            stdout: sample.into(),
            stderr: String::new(),
        }));

        let profiles = ProviderProfile::default_reference_profiles();
        let agy_reading = probe
            .probe_provider(&profiles[0], Some("agy"), None)
            .unwrap()
            .unwrap();
        assert_eq!(agy_reading.window_5h_pct, 46);
        assert_eq!(agy_reading.weekly_pct, 56);

        let claude_reading = probe
            .probe_provider(&profiles[1], Some("claude"), None)
            .unwrap();
        assert!(claude_reading.is_none());

        let failing = CliQuotaProbe::with_executor(Arc::new(StubExec {
            exit_code: 1,
            stdout: String::new(),
            stderr: "offline".into(),
        }));
        assert!(failing.probe_provider(&profiles[0], None, None).is_err());
    }
}
