use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Classification of a project managed in the portfolio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectKind {
    GitRepository,
    NonCodeWorkspace,
}

/// Operational lifecycle phase of a project inside Kleiber.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectPhase {
    Prioritized,
    Active,
    Pilot,
    Clock,
    Queue,
}

/// Domain invariant errors for projects.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ProjectError {
    #[error("project name cannot be empty")]
    EmptyName,
    #[error("project path cannot be empty")]
    EmptyPath,
    #[error("prioritized project focus cap exceeded (max {max})")]
    FocusCapExceeded { max: usize },
}

/// Core entity representing a managed project (Git repository or non-code workspace).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    id: String,
    name: String,
    relative_path: String,
    kind: ProjectKind,
    phase: ProjectPhase,
}

impl Project {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        relative_path: impl Into<String>,
        kind: ProjectKind,
        phase: ProjectPhase,
    ) -> Result<Self, ProjectError> {
        let clean_name = name.into().trim().to_string();
        if clean_name.is_empty() {
            return Err(ProjectError::EmptyName);
        }

        let clean_path = relative_path.into().trim().to_string();
        if clean_path.is_empty() {
            return Err(ProjectError::EmptyPath);
        }

        Ok(Self {
            id: id.into().trim().to_string(),
            name: clean_name,
            relative_path: clean_path,
            kind,
            phase,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn relative_path(&self) -> &str {
        &self.relative_path
    }

    pub fn kind(&self) -> ProjectKind {
        self.kind
    }

    pub fn phase(&self) -> ProjectPhase {
        self.phase
    }

    pub fn is_prioritized(&self) -> bool {
        self.phase == ProjectPhase::Prioritized
    }

    pub fn change_phase(&mut self, next_phase: ProjectPhase) {
        self.phase = next_phase;
    }
}

/// Domain service enforcing the simultaneous focus limit.
#[derive(Debug, Clone, Copy)]
pub struct FocusPolicy {
    max_prioritized: usize,
}

impl FocusPolicy {
    pub fn new(max_prioritized: usize) -> Self {
        Self { max_prioritized }
    }

    pub fn validate_portfolio(&self, projects: &[Project]) -> Result<(), ProjectError> {
        let prioritized = projects.iter().filter(|p| p.is_prioritized()).count();
        if prioritized > self.max_prioritized {
            return Err(ProjectError::FocusCapExceeded {
                max: self.max_prioritized,
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_name_or_path() {
        assert_eq!(
            Project::new(
                "p1",
                "   ",
                "~/Projects/demo",
                ProjectKind::GitRepository,
                ProjectPhase::Queue,
            ),
            Err(ProjectError::EmptyName)
        );
        assert_eq!(
            Project::new(
                "p1",
                "Demo",
                "  ",
                ProjectKind::NonCodeWorkspace,
                ProjectPhase::Active,
            ),
            Err(ProjectError::EmptyPath)
        );
    }

    #[test]
    fn normalizes_fields_and_allows_phase_transitions() {
        let mut project = Project::new(
            " p1 ",
            "  Demo App  ",
            " ~/Projects/demo ",
            ProjectKind::GitRepository,
            ProjectPhase::Queue,
        )
        .unwrap();

        assert_eq!(project.id(), "p1");
        assert_eq!(project.name(), "Demo App");
        assert_eq!(project.relative_path(), "~/Projects/demo");
        assert_eq!(project.kind(), ProjectKind::GitRepository);
        assert_eq!(project.phase(), ProjectPhase::Queue);
        assert!(!project.is_prioritized());

        project.change_phase(ProjectPhase::Prioritized);
        assert!(project.is_prioritized());
    }

    #[test]
    fn focus_policy_enforces_maximum_prioritized_projects() {
        let policy = FocusPolicy::new(2);
        let p1 = Project::new(
            "p1",
            "Alpha",
            "~/Projects/alpha",
            ProjectKind::GitRepository,
            ProjectPhase::Prioritized,
        )
        .unwrap();
        let p2 = Project::new(
            "p2",
            "Notes",
            "~/Documents/notes",
            ProjectKind::NonCodeWorkspace,
            ProjectPhase::Prioritized,
        )
        .unwrap();
        let p3 = Project::new(
            "p3",
            "Gamma",
            "~/Projects/gamma",
            ProjectKind::GitRepository,
            ProjectPhase::Queue,
        )
        .unwrap();

        assert!(policy
            .validate_portfolio(&[p1.clone(), p2.clone(), p3])
            .is_ok());

        let p4 = Project::new(
            "p4",
            "Delta",
            "~/Projects/delta",
            ProjectKind::GitRepository,
            ProjectPhase::Prioritized,
        )
        .unwrap();
        assert_eq!(
            policy.validate_portfolio(&[p1, p2, p4]),
            Err(ProjectError::FocusCapExceeded { max: 2 })
        );
    }
}
