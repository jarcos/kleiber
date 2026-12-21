use serde::Serialize;

use crate::application::ports::ConventionsStore;
use crate::domain::conventions::{plan_refresh, RefreshPlan};
use crate::domain::project::Project;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RefreshStatus {
    Outdated,
    Unchanged,
    Skipped,
    Refreshed,
    Error,
}

#[derive(Debug, Serialize)]
pub struct RefreshReport {
    pub project_id: String,
    pub project_name: String,
    pub status: RefreshStatus,
    pub detail: String,
}

/// Preview every registered project, or apply only the explicitly selected IDs.
/// Re-read each file at apply time so recent edits to its profile are preserved.
pub fn refresh_projects(
    projects: &[Project],
    store: &dyn ConventionsStore,
    template: &str,
    selected: Option<&[String]>,
) -> Vec<RefreshReport> {
    projects
        .iter()
        .filter(|project| selected.map_or(true, |ids| ids.iter().any(|id| id == project.id())))
        .map(|project| {
            let (status, detail) =
                match refresh_project(project, store, template, selected.is_some()) {
                    Ok(result) => result,
                    Err(error) => (RefreshStatus::Error, error),
                };
            RefreshReport {
                project_id: project.id().into(),
                project_name: project.name().into(),
                status,
                detail,
            }
        })
        .collect()
}

fn refresh_project(
    project: &Project,
    store: &dyn ConventionsStore,
    template: &str,
    apply: bool,
) -> Result<(RefreshStatus, String), String> {
    let path = project.relative_path();
    let Some(existing) = store.read_conventions(path)? else {
        return Ok((RefreshStatus::Skipped, "KLEIBER.md is missing".into()));
    };
    match plan_refresh(template, &existing) {
        Err(error) => Ok((RefreshStatus::Skipped, error.to_string())),
        Ok(RefreshPlan::Current(version)) => Ok((
            RefreshStatus::Unchanged,
            format!("Up to date (version {version})"),
        )),
        Ok(RefreshPlan::Newer(version)) => Ok((
            RefreshStatus::Unchanged,
            format!("Newer than embedded template (version {version})"),
        )),
        Ok(RefreshPlan::Outdated {
            from,
            to,
            content,
            external,
        }) => {
            let detail = format!("Version {from} → {to}");
            if !apply {
                return Ok((RefreshStatus::Outdated, detail));
            }
            if external {
                store.exclude_from_git(path, &["KLEIBER.md"])?;
            }
            store.write_conventions(path, &content)?;
            Ok((RefreshStatus::Refreshed, detail))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::{ProjectKind, ProjectPhase};
    use std::sync::Mutex;

    const TEMPLATE: &str = "Conventions version: **2**\n<!-- kleiber:profile:start -->\nplaceholder\n<!-- kleiber:profile:end -->";

    struct FakeStore {
        content: Mutex<Result<Option<String>, String>>,
    }

    impl ConventionsStore for FakeStore {
        fn has_conventions(&self, _: &str) -> bool {
            unreachable!()
        }
        fn read_conventions(&self, _: &str) -> Result<Option<String>, String> {
            self.content.lock().unwrap().clone()
        }
        fn write_conventions(&self, _: &str, _: &str) -> Result<(), String> {
            Err("Write failed".into())
        }
        fn exclude_from_git(&self, _: &str, _: &[&str]) -> Result<(), String> {
            unreachable!()
        }
    }

    #[test]
    fn reports_read_and_write_errors_and_rechecks_after_preview() {
        let projects = [Project::new(
            "p",
            "Project",
            "project",
            ProjectKind::GitRepository,
            ProjectPhase::Active,
        )
        .unwrap()];
        let old = TEMPLATE.replace("**2**", "**1**");
        let store = FakeStore {
            content: Mutex::new(Err("Read failed".into())),
        };
        let selected = ["p".into()];
        let report = refresh_projects(&projects, &store, TEMPLATE, None);
        assert_eq!(report[0].status, RefreshStatus::Error);
        assert_eq!(report[0].detail, "Read failed");
        *store.content.lock().unwrap() = Ok(Some(old.clone()));
        assert_eq!(
            refresh_projects(&projects, &store, TEMPLATE, None)[0].status,
            RefreshStatus::Outdated
        );
        let report = refresh_projects(&projects, &store, TEMPLATE, Some(&selected));
        assert_eq!(report[0].status, RefreshStatus::Error);
        assert_eq!(report[0].detail, "Write failed");
        assert_eq!(*store.content.lock().unwrap(), Ok(Some(old)));
        *store.content.lock().unwrap() = Ok(Some("manual file replaces old copy".into()));
        assert_eq!(
            refresh_projects(&projects, &store, TEMPLATE, Some(&selected))[0].status,
            RefreshStatus::Skipped
        );
        assert_eq!(
            *store.content.lock().unwrap(),
            Ok(Some("manual file replaces old copy".into()))
        );
    }
}
