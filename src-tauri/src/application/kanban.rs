use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::application::ports::{
    MemoryStore, ProjectRepository, TaskImporter, TaskOrderRepository, TaskRepository,
    WorkspaceInspector,
};
use crate::domain::memory::{render_kanban_markdown, MemoryDocument};
use crate::domain::task::{KanbanStatus, NewTaskInput, Task, TaskPriority};
use crate::domain::task_order::move_task as move_in_order;

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct KanbanFilter {
    pub project_id: Option<String>,
    pub status: Option<KanbanStatus>,
    pub priority: Option<TaskPriority>,
    pub prioritized_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportSummary {
    pub imported: usize,
    pub skipped_duplicates: usize,
}

pub fn list_tasks(
    project_repo: &dyn ProjectRepository,
    task_repo: &dyn TaskRepository,
    filter: &KanbanFilter,
) -> Result<Vec<Task>, String> {
    let prioritized_ids: HashSet<String> = if filter.prioritized_only {
        project_repo
            .list()?
            .into_iter()
            .filter(|p| p.is_prioritized())
            .map(|p| p.id().to_string())
            .collect()
    } else {
        HashSet::new()
    };

    let mut tasks = match &filter.project_id {
        Some(project_id) => task_repo.list_by_project(project_id)?,
        None => task_repo.list_all()?,
    };

    tasks.retain(|t| {
        if filter.prioritized_only && !prioritized_ids.contains(t.project_id()) {
            return false;
        }
        if let Some(status) = filter.status {
            if t.status() != status {
                return false;
            }
        }
        if let Some(priority) = filter.priority {
            if t.priority() != priority {
                return false;
            }
        }
        true
    });

    tasks.sort_by_key(|t| t.priority());
    Ok(tasks)
}

pub fn create_task(
    project_repo: &dyn ProjectRepository,
    task_repo: &dyn TaskRepository,
    input: NewTaskInput,
) -> Result<Task, String> {
    if project_repo.find_by_id(&input.project_id)?.is_none() {
        return Err(format!("project '{}' does not exist", input.project_id));
    }
    let task = Task::new(input).map_err(|e| e.to_string())?;
    task_repo.save(&task)?;
    Ok(task)
}

pub fn move_task(
    task_repo: &dyn TaskRepository,
    task_id: &str,
    next_status: KanbanStatus,
) -> Result<Task, String> {
    let mut task = task_repo
        .find_by_id(task_id)?
        .ok_or_else(|| format!("task '{task_id}' does not exist"))?;

    let project_tasks = task_repo.list_by_project(task.project_id())?;
    let done_ids: HashSet<String> = project_tasks
        .iter()
        .filter(|t| t.is_done())
        .flat_map(|t| {
            let mut keys = vec![t.id().to_string()];
            if let Some(code) = t.external_code() {
                keys.push(code.to_string());
            }
            keys
        })
        .collect();

    task.move_to(next_status, &done_ids)
        .map_err(|e| e.to_string())?;
    task_repo.save(&task)?;
    Ok(task)
}

pub fn block_task(
    task_repo: &dyn TaskRepository,
    task_id: &str,
    reason: &str,
) -> Result<Task, String> {
    let mut task = task_repo
        .find_by_id(task_id)?
        .ok_or_else(|| format!("task '{task_id}' does not exist"))?;
    task.block(reason).map_err(|e| e.to_string())?;
    task_repo.save(&task)?;
    Ok(task)
}

pub fn unblock_task(task_repo: &dyn TaskRepository, task_id: &str) -> Result<Task, String> {
    let mut task = task_repo
        .find_by_id(task_id)?
        .ok_or_else(|| format!("task '{task_id}' does not exist"))?;
    task.unblock();
    task_repo.save(&task)?;
    Ok(task)
}

/// Idempotent one-shot import: an invalid entry imports nothing, and it never duplicates tasks already imported by id, code, or title.
pub fn import_tasks_from_source(
    project_repo: &dyn ProjectRepository,
    task_repo: &dyn TaskRepository,
    importer: &dyn TaskImporter,
    project_id: &str,
    file_path: &str,
) -> Result<ImportSummary, String> {
    if project_repo.find_by_id(project_id)?.is_none() {
        return Err(format!("project '{project_id}' does not exist"));
    }

    let existing = task_repo.list_by_project(project_id)?;
    let mut seen_keys: HashSet<String> = existing
        .iter()
        .flat_map(|t| {
            let mut keys = vec![t.id().to_string(), t.title().to_lowercase()];
            if let Some(code) = t.external_code() {
                keys.push(code.to_string());
            }
            keys
        })
        .collect();

    let candidates = importer.read_from_path(project_id, file_path)?;
    let mut accepted = Vec::new();
    let mut skipped_duplicates = 0;

    for input in candidates {
        let ext = input.external_code.clone();
        let title_key = input.title.trim().to_lowercase();
        let duplicated = seen_keys.contains(&input.id)
            || ext.as_ref().is_some_and(|code| seen_keys.contains(code))
            || seen_keys.contains(&title_key);

        if duplicated {
            skipped_duplicates += 1;
            continue;
        }

        let task = Task::new(input).map_err(|e| e.to_string())?;
        seen_keys.insert(task.id().to_string());
        seen_keys.insert(title_key);
        if let Some(code) = task.external_code() {
            seen_keys.insert(code.to_string());
        }
        accepted.push(task);
    }

    for task in &accepted {
        task_repo.save(task)?;
    }

    Ok(ImportSummary {
        imported: accepted.len(),
        skipped_duplicates,
    })
}

pub fn read_project_memory(
    project_repo: &dyn ProjectRepository,
    store: &dyn MemoryStore,
    project_id: &str,
) -> Result<MemoryDocument, String> {
    let project = project_repo
        .find_by_id(project_id)?
        .ok_or_else(|| format!("project '{project_id}' does not exist"))?;

    match store.read_memory(project.relative_path())? {
        Some(content) => Ok(MemoryDocument::from_content(project.id(), content)),
        None => Ok(MemoryDocument::initial_template(&project)),
    }
}

pub fn save_project_memory(
    project_repo: &dyn ProjectRepository,
    store: &dyn MemoryStore,
    project_id: &str,
    content: &str,
) -> Result<MemoryDocument, String> {
    let project = project_repo
        .find_by_id(project_id)?
        .ok_or_else(|| format!("project '{project_id}' does not exist"))?;

    store.save_memory(project.relative_path(), content)?;
    Ok(MemoryDocument::from_content(project.id(), content))
}

/// Generates and persists a rich L0 `MEMORY.md` from workspace metadata + Kanban tasks.
/// When `overwrite` is `false` and `MEMORY.md` already exists on disk, preserves it untouched.
pub fn bootstrap_project_memory(
    project_repo: &dyn ProjectRepository,
    task_repo: &dyn TaskRepository,
    store: &dyn MemoryStore,
    inspector: &dyn WorkspaceInspector,
    project_id: &str,
    overwrite: bool,
) -> Result<MemoryDocument, String> {
    let project = project_repo
        .find_by_id(project_id)?
        .ok_or_else(|| format!("project '{project_id}' does not exist"))?;

    if !overwrite {
        if let Some(existing) = store.read_memory(project.relative_path())? {
            return Ok(MemoryDocument::from_content(project.id(), existing));
        }
    }

    let tasks = task_repo.list_by_project(project_id)?;
    let snapshot = inspector.inspect(project.relative_path(), project.kind());
    let doc = MemoryDocument::bootstrap_template(&project, &tasks, &snapshot);
    // Opening a project whose folder is gone only shows the template; asking to write it fails.
    if overwrite || store.workspace_exists(project.relative_path()) {
        store.save_memory(project.relative_path(), &doc.content)?;
    }
    Ok(doc)
}

/// Moves a task to `to_index` among the tasks of its project that share its status. Positions are
/// saved atomically, so a failure leaves the previous order untouched.
pub fn reorder_task(
    task_repo: &dyn TaskRepository,
    order_repo: &dyn TaskOrderRepository,
    task_id: &str,
    to_index: usize,
) -> Result<(), String> {
    let task = task_repo
        .find_by_id(task_id)?
        .ok_or_else(|| format!("task '{task_id}' does not exist"))?;
    let group: Vec<String> = task_repo
        .list_by_project(task.project_id())?
        .iter()
        .filter(|t| t.status() == task.status())
        .map(|t| t.id().to_string())
        .collect();
    let reordered = move_in_order(&group, task_id, to_index).map_err(|e| e.to_string())?;
    if reordered != group {
        order_repo.reorder(task.project_id(), &reordered)?;
    }
    Ok(())
}

pub fn export_project_kanban(
    project_repo: &dyn ProjectRepository,
    task_repo: &dyn TaskRepository,
    store: &dyn MemoryStore,
    project_id: &str,
) -> Result<String, String> {
    let project = project_repo
        .find_by_id(project_id)?
        .ok_or_else(|| format!("project '{project_id}' does not exist"))?;
    let tasks = task_repo.list_by_project(project_id)?;
    let markdown = render_kanban_markdown(&project, &tasks);
    store.save_kanban_md(project.relative_path(), &markdown)
}

/// Moves a project's legacy `docs/handoffs/` files into `~/.kleiber/handoffs/`.
pub fn migrate_project_handoffs(
    project_repo: &dyn ProjectRepository,
    store: &dyn MemoryStore,
    project_id: &str,
) -> Result<usize, String> {
    let project = project_repo
        .find_by_id(project_id)?
        .ok_or_else(|| format!("project '{project_id}' does not exist"))?;
    store.migrate_legacy_handoffs(project.id(), project.relative_path())
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;
    use crate::domain::project::{Project, ProjectKind, ProjectPhase};
    use crate::domain::routing::TaskComplexity;

    struct FakeProjectRepo(Mutex<Vec<Project>>);
    impl ProjectRepository for FakeProjectRepo {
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
            self.0.lock().unwrap().push(project.clone());
            Ok(())
        }
    }

    struct FakeTaskRepo(Mutex<Vec<Task>>);
    impl TaskRepository for FakeTaskRepo {
        fn list_all(&self) -> Result<Vec<Task>, String> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn list_by_project(&self, project_id: &str) -> Result<Vec<Task>, String> {
            Ok(self
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|t| t.project_id() == project_id)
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
            guard.retain(|t| t.id() != task.id());
            guard.push(task.clone());
            Ok(())
        }
    }

    struct FakeMemoryStore {
        memories: Mutex<HashMap<String, String>>,
        kanbans: Mutex<HashMap<String, String>>,
    }
    impl MemoryStore for FakeMemoryStore {
        fn read_memory(&self, project_path: &str) -> Result<Option<String>, String> {
            Ok(self.memories.lock().unwrap().get(project_path).cloned())
        }
        fn save_memory(&self, project_path: &str, content: &str) -> Result<(), String> {
            self.memories
                .lock()
                .unwrap()
                .insert(project_path.to_string(), content.to_string());
            Ok(())
        }
        fn save_kanban_md(&self, project_path: &str, content: &str) -> Result<String, String> {
            self.kanbans
                .lock()
                .unwrap()
                .insert(project_path.to_string(), content.to_string());
            Ok(format!("{project_path}/kanban.md"))
        }
        fn workspace_exists(&self, project_path: &str) -> bool {
            !project_path.contains("moved-away")
        }
        fn migrate_legacy_handoffs(&self, project_id: &str, path: &str) -> Result<usize, String> {
            assert_eq!(project_id, "p1");
            Ok(if path.is_empty() { 0 } else { 3 })
        }
    }

    #[test]
    fn migrates_handoffs_of_an_existing_project_only() {
        let projects = sample_projects();
        let store = FakeMemoryStore {
            memories: Mutex::new(HashMap::new()),
            kanbans: Mutex::new(HashMap::new()),
        };
        assert_eq!(migrate_project_handoffs(&projects, &store, "p1"), Ok(3));
        assert!(migrate_project_handoffs(&projects, &store, "nope").is_err());
    }

    struct FakeImporter(Vec<NewTaskInput>);
    impl TaskImporter for FakeImporter {
        fn read_from_path(
            &self,
            _project_id: &str,
            _file_path: &str,
        ) -> Result<Vec<NewTaskInput>, String> {
            Ok(self.0.clone())
        }
    }

    fn sample_projects() -> FakeProjectRepo {
        let p1 = Project::new(
            "p1",
            "Focus App",
            "~/Projects/one",
            ProjectKind::GitRepository,
            ProjectPhase::Prioritized,
        )
        .unwrap();
        let p2 = Project::new(
            "p2",
            "Notes",
            "~/Projects/two",
            ProjectKind::NonCodeWorkspace,
            ProjectPhase::Queue,
        )
        .unwrap();
        FakeProjectRepo(Mutex::new(vec![p1, p2]))
    }

    #[test]
    fn handles_full_task_lifecycle_filters_blockers_and_dependencies() {
        let project_repo = sample_projects();
        let task_repo = FakeTaskRepo(Mutex::new(vec![]));

        let t1 = create_task(
            &project_repo,
            &task_repo,
            NewTaskInput {
                id: "t1".into(),
                project_id: "p1".into(),
                external_code: Some("k1".into()),
                title: "Base".into(),
                description: String::new(),
                status: KanbanStatus::Todo,
                priority: TaskPriority::High,
                complexity: TaskComplexity::Light,
                verification_command: None,
                depends_on: vec![],
                blocked_by: None,
            },
        )
        .unwrap();

        create_task(
            &project_repo,
            &task_repo,
            NewTaskInput {
                id: "t2".into(),
                project_id: "p1".into(),
                external_code: None,
                title: "Dependent".into(),
                description: String::new(),
                status: KanbanStatus::Todo,
                priority: TaskPriority::Medium,
                complexity: TaskComplexity::Standard,
                verification_command: None,
                depends_on: vec!["k1".into()],
                blocked_by: None,
            },
        )
        .unwrap();

        create_task(
            &project_repo,
            &task_repo,
            NewTaskInput {
                id: "t3".into(),
                project_id: "p2".into(),
                external_code: None,
                title: "Secondary".into(),
                description: String::new(),
                status: KanbanStatus::Backlog,
                priority: TaskPriority::Low,
                complexity: TaskComplexity::Light,
                verification_command: None,
                depends_on: vec![],
                blocked_by: None,
            },
        )
        .unwrap();

        assert!(move_task(&task_repo, "t2", KanbanStatus::InProgress).is_err());

        move_task(&task_repo, t1.id(), KanbanStatus::Done).unwrap();
        let active = move_task(&task_repo, "t2", KanbanStatus::InProgress).unwrap();
        assert_eq!(active.status(), KanbanStatus::InProgress);

        let blocked = block_task(&task_repo, "t2", "Needs decision").unwrap();
        assert_eq!(blocked.status(), KanbanStatus::AwaitingDecision);
        let unblocked = unblock_task(&task_repo, "t2").unwrap();
        assert_eq!(unblocked.status(), KanbanStatus::Todo);

        let filtered = list_tasks(
            &project_repo,
            &task_repo,
            &KanbanFilter {
                prioritized_only: true,
                status: Some(KanbanStatus::Todo),
                priority: Some(TaskPriority::Medium),
                project_id: None,
            },
        )
        .unwrap();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].id(), "t2");
    }

    #[test]
    fn an_invalid_entry_imports_nothing() {
        let entry = |id: &str, depends_on: Vec<String>| NewTaskInput {
            id: format!("p1-{id}"),
            project_id: "p1".into(),
            external_code: Some(id.into()),
            title: id.into(),
            description: String::new(),
            status: KanbanStatus::Todo,
            priority: TaskPriority::Medium,
            complexity: TaskComplexity::Light,
            verification_command: None,
            depends_on,
            blocked_by: None,
        };
        let importer = FakeImporter(vec![
            entry("ok", vec![]),
            entry("loop", vec!["loop".into()]),
        ]);
        let tasks = FakeTaskRepo(Mutex::new(vec![]));
        let error = import_tasks_from_source(&sample_projects(), &tasks, &importer, "p1", "f.json")
            .unwrap_err();
        assert!(error.contains("p1-loop"), "{error}");
        assert!(tasks.list_all().unwrap().is_empty());
    }

    #[test]
    fn imports_idempotently_manages_memory_and_validates_missing_entities() {
        let project_repo = sample_projects();
        let task_repo = FakeTaskRepo(Mutex::new(vec![]));
        let store = FakeMemoryStore {
            memories: Mutex::new(HashMap::new()),
            kanbans: Mutex::new(HashMap::new()),
        };

        let importer = FakeImporter(vec![NewTaskInput {
            id: "imp-1".into(),
            project_id: "p1".into(),
            external_code: Some("ext-1".into()),
            title: "Migrate board".into(),
            description: "Detail".into(),
            status: KanbanStatus::Todo,
            priority: TaskPriority::High,
            complexity: TaskComplexity::Standard,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        }]);

        assert_eq!(
            import_tasks_from_source(&project_repo, &task_repo, &importer, "p1", "f.json").unwrap(),
            ImportSummary {
                imported: 1,
                skipped_duplicates: 0
            }
        );
        assert_eq!(
            import_tasks_from_source(&project_repo, &task_repo, &importer, "p1", "f.json").unwrap(),
            ImportSummary {
                imported: 0,
                skipped_duplicates: 1
            }
        );

        let initial = read_project_memory(&project_repo, &store, "p1").unwrap();
        assert!(initial.content.contains("# MEMORY.md — Focus App"));

        save_project_memory(&project_repo, &store, "p1", "# MEMORY.md\n- Updated").unwrap();
        assert!(read_project_memory(&project_repo, &store, "p1")
            .unwrap()
            .content
            .contains("Updated"));

        let path = export_project_kanban(&project_repo, &task_repo, &store, "p1").unwrap();
        assert_eq!(path, "~/Projects/one/kanban.md");
        assert!(store
            .kanbans
            .lock()
            .unwrap()
            .get("~/Projects/one")
            .unwrap()
            .contains("Migrate board"));

        assert!(create_task(
            &project_repo,
            &task_repo,
            NewTaskInput {
                id: "x".into(),
                project_id: "missing".into(),
                external_code: None,
                title: "X".into(),
                description: String::new(),
                status: KanbanStatus::Todo,
                priority: TaskPriority::Low,
                complexity: TaskComplexity::Light,
                verification_command: None,
                depends_on: vec![],
                blocked_by: None,
            }
        )
        .is_err());
        assert!(move_task(&task_repo, "missing", KanbanStatus::Done).is_err());
        assert!(block_task(&task_repo, "missing", "reason").is_err());
        assert!(unblock_task(&task_repo, "missing").is_err());
        assert!(import_tasks_from_source(
            &project_repo,
            &task_repo,
            &importer,
            "missing",
            "f.json"
        )
        .is_err());
        assert!(read_project_memory(&project_repo, &store, "missing").is_err());
        assert!(save_project_memory(&project_repo, &store, "missing", "").is_err());
        assert!(export_project_kanban(&project_repo, &task_repo, &store, "missing").is_err());

        let by_proj = list_tasks(
            &project_repo,
            &task_repo,
            &KanbanFilter {
                project_id: Some("p1".into()),
                status: None,
                priority: None,
                prioritized_only: false,
            },
        )
        .unwrap();
        assert_eq!(by_proj.len(), 1);
    }

    #[test]
    fn bootstraps_project_memory_preserving_existing_unless_overwrite_requested() {
        struct StubInspector;
        impl WorkspaceInspector for StubInspector {
            fn inspect(&self, _: &str, _: ProjectKind) -> crate::domain::memory::WorkspaceSnapshot {
                crate::domain::memory::WorkspaceSnapshot {
                    summary: Some("Inspected repo summary".into()),
                    git_branch: Some("main".into()),
                    git_remote: None,
                    gate_command: Some("sh .gate".into()),
                    recent_commits: vec!["1111111 2026-12-07 init".into()],
                    pointers: vec!["AGENTS.md".into()],
                    ..Default::default()
                }
            }
        }

        let project = Project::new(
            "p1",
            "Kleiber",
            "~/Projects/kleiber",
            ProjectKind::GitRepository,
            ProjectPhase::Prioritized,
        )
        .unwrap();
        let project_repo = FakeProjectRepo(Mutex::new(vec![project]));
        let task_repo = FakeTaskRepo(Mutex::new(vec![]));
        let store = FakeMemoryStore {
            memories: Mutex::new(HashMap::new()),
            kanbans: Mutex::new(HashMap::new()),
        };

        let created = bootstrap_project_memory(
            &project_repo,
            &task_repo,
            &store,
            &StubInspector,
            "p1",
            false,
        )
        .unwrap();
        assert!(created.content.contains("Inspected repo summary"));
        assert!(created.content.contains("1111111"));

        save_project_memory(&project_repo, &store, "p1", "# Custom user notes\n").unwrap();
        let kept = bootstrap_project_memory(
            &project_repo,
            &task_repo,
            &store,
            &StubInspector,
            "p1",
            false,
        )
        .unwrap();
        assert_eq!(kept.content, "# Custom user notes\n");

        let refreshed = bootstrap_project_memory(
            &project_repo,
            &task_repo,
            &store,
            &StubInspector,
            "p1",
            true,
        )
        .unwrap();
        assert!(refreshed.content.contains("Inspected repo summary"));
        assert!(bootstrap_project_memory(
            &project_repo,
            &task_repo,
            &store,
            &StubInspector,
            "missing",
            false
        )
        .is_err());

        // Opening a project whose folder is gone shows the template without writing it.
        project_repo
            .save(
                &Project::new(
                    "gone",
                    "Gone",
                    "~/moved-away",
                    ProjectKind::GitRepository,
                    ProjectPhase::Active,
                )
                .unwrap(),
            )
            .unwrap();
        let shown = bootstrap_project_memory(
            &project_repo,
            &task_repo,
            &store,
            &StubInspector,
            "gone",
            false,
        )
        .unwrap();
        assert!(shown.content.contains("Gone"));
        assert_eq!(store.read_memory("~/moved-away").unwrap(), None);
    }
    struct FakeOrder {
        calls: Mutex<Vec<(String, Vec<String>)>>,
        fail: bool,
    }
    impl TaskOrderRepository for FakeOrder {
        fn reorder(&self, project_id: &str, ordered_ids: &[String]) -> Result<(), String> {
            if self.fail {
                return Err("disk full".into());
            }
            self.calls
                .lock()
                .unwrap()
                .push((project_id.into(), ordered_ids.to_vec()));
            Ok(())
        }
    }

    fn board_task(id: &str, project_id: &str, status: KanbanStatus) -> Task {
        Task::new(NewTaskInput {
            id: id.into(),
            project_id: project_id.into(),
            external_code: None,
            title: id.into(),
            description: String::new(),
            status,
            priority: TaskPriority::Medium,
            complexity: TaskComplexity::Light,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        })
        .unwrap()
    }

    fn board() -> FakeTaskRepo {
        FakeTaskRepo(Mutex::new(vec![
            board_task("t1", "p1", KanbanStatus::Todo),
            board_task("d1", "p1", KanbanStatus::Done),
            board_task("t2", "p1", KanbanStatus::Todo),
            board_task("o1", "p2", KanbanStatus::Todo),
            board_task("t3", "p1", KanbanStatus::Todo),
        ]))
    }

    #[test]
    fn reorder_task_moves_within_the_status_group_of_its_project() {
        let tasks = board();
        let order = FakeOrder {
            calls: Mutex::new(vec![]),
            fail: false,
        };

        reorder_task(&tasks, &order, "t3", 0).unwrap();

        assert_eq!(
            *order.calls.lock().unwrap(),
            vec![(
                "p1".to_string(),
                vec!["t3".to_string(), "t1".into(), "t2".into()]
            )]
        );
    }

    #[test]
    fn reorder_task_skips_the_write_when_nothing_moves() {
        let tasks = board();
        let order = FakeOrder {
            calls: Mutex::new(vec![]),
            fail: false,
        };

        reorder_task(&tasks, &order, "t2", 1).unwrap();

        assert!(order.calls.lock().unwrap().is_empty());
    }

    #[test]
    fn reorder_task_rejects_unknown_tasks_and_out_of_range_targets() {
        let tasks = board();
        let order = FakeOrder {
            calls: Mutex::new(vec![]),
            fail: false,
        };

        assert!(reorder_task(&tasks, &order, "ghost", 0)
            .unwrap_err()
            .contains("does not exist"));
        // "d1" is the only Done task of p1: index 1 does not exist in its group.
        assert!(reorder_task(&tasks, &order, "d1", 1)
            .unwrap_err()
            .contains("out of range"));
        assert!(order.calls.lock().unwrap().is_empty());
    }

    #[test]
    fn reorder_task_surfaces_a_persistence_failure() {
        let tasks = board();
        let order = FakeOrder {
            calls: Mutex::new(vec![]),
            fail: true,
        };

        assert_eq!(
            reorder_task(&tasks, &order, "t3", 0).unwrap_err(),
            "disk full"
        );
    }
}
