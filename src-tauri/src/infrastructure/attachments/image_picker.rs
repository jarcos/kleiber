use std::sync::Arc;

use crate::application::ports::{AgentCommandSpec, ImagePicker};
use crate::infrastructure::agents::executor::{ProcessExecutor, SystemProcessExecutor};

/// Native image chooser backed by `osascript` on macOS.
pub struct OsImagePicker {
    executor: Arc<dyn ProcessExecutor>,
}

impl OsImagePicker {
    pub fn system() -> Self {
        Self {
            executor: Arc::new(SystemProcessExecutor),
        }
    }

    pub fn with_executor(executor: Arc<dyn ProcessExecutor>) -> Self {
        Self { executor }
    }
}

const PICKER_SCRIPT: [&str; 6] = [
    "set picks to choose file of type {\"public.png\", \"public.jpeg\", \"com.compuserve.gif\", \"org.webmproject.webp\"} with prompt \"Attach images\" with multiple selections allowed",
    "set out to \"\"",
    "repeat with f in picks",
    "set out to out & POSIX path of f & linefeed",
    "end repeat",
    "out",
];

impl ImagePicker for OsImagePicker {
    fn pick_images(&self) -> Result<Vec<String>, String> {
        let mut args = Vec::new();
        for line in PICKER_SCRIPT {
            args.push("-e".to_string());
            args.push(line.to_string());
        }
        let output = self.executor.execute(&AgentCommandSpec {
            program: "osascript".to_string(),
            args,
            env: vec![],
            working_dir: std::env::temp_dir().display().to_string(),
            command_preview: "osascript -e 'choose file'".to_string(),
        })?;

        if output.exit_code == 0 {
            return Ok(output
                .stdout
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_string)
                .collect());
        }
        let stderr = output.stderr.to_lowercase();
        if stderr.contains("user canceled") || stderr.contains("-128") {
            return Ok(vec![]);
        }
        Err(format!(
            "failed to open image picker: {}",
            output.stderr.trim()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::agents::executor::ProcessOutput;

    struct Canned(ProcessOutput);
    impl ProcessExecutor for Canned {
        fn execute(&self, spec: &AgentCommandSpec) -> Result<ProcessOutput, String> {
            assert_eq!(spec.program, "osascript");
            assert!(spec
                .args
                .iter()
                .any(|a| a.contains("public.webp") || a.contains("org.webmproject.webp")));
            Ok(self.0.clone())
        }
    }

    fn picker(exit_code: i32, stdout: &str, stderr: &str) -> OsImagePicker {
        OsImagePicker::with_executor(Arc::new(Canned(ProcessOutput {
            exit_code,
            stdout: stdout.into(),
            stderr: stderr.into(),
        })))
    }

    #[test]
    fn returns_every_picked_path() {
        let picked = picker(0, "/a/one.png\n/b/two.jpg\n\n", "")
            .pick_images()
            .unwrap();
        assert_eq!(picked, vec!["/a/one.png", "/b/two.jpg"]);
    }

    #[test]
    fn cancelling_returns_nothing_and_other_failures_are_errors() {
        assert!(picker(1, "", "execution error: User canceled. (-128)")
            .pick_images()
            .unwrap()
            .is_empty());
        let err = picker(1, "", "osascript unavailable")
            .pick_images()
            .unwrap_err();
        assert!(err.contains("osascript unavailable"));
    }
}
