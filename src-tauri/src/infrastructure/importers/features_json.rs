use std::fs;

use serde::Deserialize;

use crate::application::ports::TaskImporter;
use crate::domain::routing::TaskComplexity;
use crate::domain::task::{KanbanStatus, NewTaskInput, TaskPriority};
use crate::infrastructure::config::expand_user_path;

#[derive(Debug, Deserialize)]
struct FeaturesFile {
    #[serde(alias = "tareas")]
    tasks: Vec<FeatureTaskJson>,
}

#[derive(Debug, Deserialize)]
struct FeatureTaskJson {
    id: String,
    #[serde(alias = "titulo")]
    title: String,
    #[serde(default, alias = "porque")]
    why: Option<String>,
    #[serde(default, alias = "detalle")]
    detail: Option<String>,
    #[serde(default)]
    check: Option<String>,
    #[serde(default, alias = "depende_de")]
    depends_on: Vec<String>,
    #[serde(default, alias = "hecha")]
    done: bool,
    #[serde(default, alias = "bloqueada_por")]
    blocked_by: Option<String>,
    #[serde(default, alias = "prioridad")]
    priority: Option<u8>,
}

/// One-shot importer for `FEATURES.json` (accepts both English and legacy Spanish keys).
pub struct FeaturesJsonImporter;

impl FeaturesJsonImporter {
    pub fn parse(project_id: &str, content: &str) -> Result<Vec<NewTaskInput>, String> {
        let file: FeaturesFile = serde_json::from_str(content)
            .map_err(|e| format!("failed to parse FEATURES.json: {e}"))?;

        let mut result = Vec::with_capacity(file.tasks.len());
        for item in file.tasks {
            let mut parts = Vec::new();
            if let Some(w) = item.why.filter(|s| !s.trim().is_empty()) {
                parts.push(w);
            }
            if let Some(d) = item.detail.filter(|s| !s.trim().is_empty()) {
                parts.push(d);
            }

            let status = if item.done {
                KanbanStatus::Done
            } else if item
                .blocked_by
                .as_deref()
                .is_some_and(|b| !b.trim().is_empty())
            {
                KanbanStatus::AwaitingDecision
            } else {
                KanbanStatus::Todo
            };

            let priority = match item.priority {
                Some(1 | 2) => TaskPriority::High,
                Some(3 | 4) => TaskPriority::Medium,
                Some(_) => TaskPriority::Low,
                None => TaskPriority::Medium,
            };

            result.push(NewTaskInput {
                id: format!("{project_id}-{}", item.id.trim()),
                project_id: project_id.to_string(),
                external_code: Some(item.id),
                title: item.title,
                description: parts.join("\n\n"),
                status,
                priority,
                complexity: TaskComplexity::Standard,
                verification_command: item.check,
                depends_on: item.depends_on,
                blocked_by: item.blocked_by,
            });
        }
        Ok(result)
    }
}

impl TaskImporter for FeaturesJsonImporter {
    fn read_from_path(
        &self,
        project_id: &str,
        file_path: &str,
    ) -> Result<Vec<NewTaskInput>, String> {
        let path = expand_user_path(file_path);
        let content = fs::read_to_string(&path)
            .map_err(|e| format!("failed to read '{}': {e}", path.display()))?;
        Self::parse(project_id, &content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_features_json_in_english_and_legacy_spanish_formats() {
        let json = r#"{
            "tareas": [
                {
                    "id": "t1",
                    "titulo": "First task",
                    "porque": "Reason",
                    "detalle": "Technical detail",
                    "check": "sh .gate",
                    "depende_de": [],
                    "hecha": true,
                    "prioridad": 1
                },
                {
                    "id": "t2",
                    "title": "Blocked task",
                    "depends_on": ["t1"],
                    "done": false,
                    "blocked_by": "Awaiting choice",
                    "priority": 5
                }
            ]
        }"#;

        let tasks = FeaturesJsonImporter::parse("proj", json).unwrap();
        assert_eq!(tasks.len(), 2);
        assert_eq!(tasks[0].id, "proj-t1");
        assert_eq!(tasks[0].status, KanbanStatus::Done);
        assert_eq!(tasks[0].priority, TaskPriority::High);
        assert!(tasks[0].description.contains("Technical detail"));

        assert_eq!(tasks[1].status, KanbanStatus::AwaitingDecision);
        assert_eq!(tasks[1].priority, TaskPriority::Low);
        assert_eq!(tasks[1].depends_on, vec!["t1"]);
    }

    #[test]
    fn reads_features_json_from_disk() {
        let path = std::env::temp_dir().join(format!(
            "kleiber-features-en-test-{}.json",
            std::process::id()
        ));
        fs::write(&path, r#"{"tasks":[{"id":"a1","title":"From disk"}]}"#).unwrap();
        let tasks = FeaturesJsonImporter
            .read_from_path("demo", path.to_str().unwrap())
            .unwrap();
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].external_code.as_deref(), Some("a1"));
        let _ = fs::remove_file(&path);
    }
}
