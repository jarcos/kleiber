use serde::{Deserialize, Serialize};

use crate::application::ports::ProjectRepository;
use crate::domain::project::{FocusPolicy, Project, ProjectKind, ProjectPhase};

pub const DEFAULT_MAX_PRIORITIZED: usize = 3;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RegisterProjectCommand {
    pub id: String,
    pub name: String,
    pub relative_path: String,
    pub kind: ProjectKind,
    pub phase: ProjectPhase,
}

/// Lists all projects placing prioritized ones first, then sorted alphabetically.
pub fn list_projects(repo: &dyn ProjectRepository) -> Result<Vec<Project>, String> {
    let mut projects = repo.list()?;
    projects.sort_by(|a, b| {
        b.is_prioritized()
            .cmp(&a.is_prioritized())
            .then_with(|| a.name().to_lowercase().cmp(&b.name().to_lowercase()))
    });
    Ok(projects)
}

/// Registers a project enforcing invariants and the simultaneous focus cap.
pub fn register_project(
    repo: &dyn ProjectRepository,
    command: RegisterProjectCommand,
    max_prioritized: usize,
) -> Result<Project, String> {
    let project = Project::new(
        command.id,
        command.name,
        command.relative_path,
        command.kind,
        command.phase,
    )
    .map_err(|e| e.to_string())?;

    let mut portfolio = repo.list()?;
    portfolio.retain(|p| p.id() != project.id());
    portfolio.push(project.clone());

    FocusPolicy::new(max_prioritized)
        .validate_portfolio(&portfolio)
        .map_err(|e| e.to_string())?;

    repo.save(&project)?;
    Ok(project)
}

/// Changes a project's phase while respecting the focus cap.
pub fn change_project_phase(
    repo: &dyn ProjectRepository,
    project_id: &str,
    next_phase: ProjectPhase,
    max_prioritized: usize,
) -> Result<Project, String> {
    let mut project = repo
        .find_by_id(project_id)?
        .ok_or_else(|| format!("project '{project_id}' does not exist"))?;

    project.change_phase(next_phase);

    let mut portfolio = repo.list()?;
    for item in &mut portfolio {
        if item.id() == project_id {
            *item = project.clone();
        }
    }

    FocusPolicy::new(max_prioritized)
        .validate_portfolio(&portfolio)
        .map_err(|e| e.to_string())?;

    repo.save(&project)?;
    Ok(project)
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    struct InMemoryProjectRepo(Mutex<Vec<Project>>);

    impl ProjectRepository for InMemoryProjectRepo {
        fn list(&self) -> Result<Vec<Project>, String> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn find_by_id(&self, id: &str) -> Result<Option<Project>, String> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .find(|p| p.id() == id)
                .cloned())
        }
        fn save(&self, project: &Project) -> Result<(), String> {
            let mut guard = self.0.lock().unwrap();
            guard.retain(|p| p.id() != project.id());
            guard.push(project.clone());
            Ok(())
        }
    }

    #[test]
    fn registers_sorts_prioritized_first_and_enforces_focus_cap() {
        let repo = InMemoryProjectRepo(Mutex::new(vec![]));

        register_project(
            &repo,
            RegisterProjectCommand {
                id: "p1".into(),
                name: "Zeta".into(),
                relative_path: "~/Projects/zeta".into(),
                kind: ProjectKind::GitRepository,
                phase: ProjectPhase::Queue,
            },
            2,
        )
        .unwrap();

        register_project(
            &repo,
            RegisterProjectCommand {
                id: "p2".into(),
                name: "Alpha".into(),
                relative_path: "~/Documents/studies".into(),
                kind: ProjectKind::NonCodeWorkspace,
                phase: ProjectPhase::Prioritized,
            },
            2,
        )
        .unwrap();

        let listed = list_projects(&repo).unwrap();
        assert_eq!(listed[0].id(), "p2");
        assert_eq!(listed[1].id(), "p1");

        change_project_phase(&repo, "p1", ProjectPhase::Prioritized, 2).unwrap();

        assert!(register_project(
            &repo,
            RegisterProjectCommand {
                id: "p3".into(),
                name: "Beta".into(),
                relative_path: "~/Projects/beta".into(),
                kind: ProjectKind::GitRepository,
                phase: ProjectPhase::Prioritized,
            },
            2,
        )
        .is_err());

        assert!(change_project_phase(&repo, "missing", ProjectPhase::Queue, 2).is_err());
    }
}
