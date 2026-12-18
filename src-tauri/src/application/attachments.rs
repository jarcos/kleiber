use serde::{Deserialize, Serialize};

use crate::application::ports::{
    AttachmentStore, ImagePicker, ProjectRepository, SessionRepository, TaskDeleter, TaskRepository,
};
use crate::domain::attachment::{
    data_url, file_name_of, image_mime_for, AttachmentCandidate, AttachmentPolicy,
    ResolvedAttachment, TaskAttachment,
};
use crate::domain::session::SessionStatus;
use crate::domain::task::{NewTaskInput, Task};

/// What the UI needs to show one picked or dropped file before the task is saved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageSourcePreview {
    pub path: String,
    pub file_name: String,
    pub size_bytes: u64,
    pub data_url: Option<String>,
    /// Why the file cannot be attached; `None` when it can.
    pub error: Option<String>,
}

/// Checks each file on its own (type, emptiness, size) and builds a thumbnail for the good ones.
/// Count and duplicate limits are checked when the task is saved.
pub fn preview_image_sources(
    store: &dyn AttachmentStore,
    paths: &[String],
) -> Vec<ImageSourcePreview> {
    paths
        .iter()
        .map(|path| {
            let file_name = file_name_of(path);
            let failed = |size_bytes: u64, error: String| ImageSourcePreview {
                path: path.clone(),
                file_name: file_name.clone(),
                size_bytes,
                data_url: None,
                error: Some(error),
            };
            let size = match store.source_size(path) {
                Ok(size) => size,
                Err(e) => return failed(0, format!("'{file_name}' cannot be read: {e}")),
            };
            let candidate = AttachmentCandidate {
                file_name: file_name.clone(),
                size_bytes: size,
            };
            let planned = match AttachmentPolicy::plan("preview", &[], &[candidate]) {
                Ok(planned) => planned,
                Err(e) => return failed(size, e.to_string()),
            };
            match store.read_source(path) {
                Ok(bytes) => ImageSourcePreview {
                    path: path.clone(),
                    file_name: file_name.clone(),
                    size_bytes: size,
                    data_url: Some(data_url(&planned[0].mime_type, &bytes)),
                    error: None,
                },
                Err(e) => failed(size, format!("'{file_name}' cannot be read: {e}")),
            }
        })
        .collect()
}

/// Opens the native image chooser.
pub fn pick_image_files(picker: &dyn ImagePicker) -> Result<Vec<String>, String> {
    picker.pick_images()
}

fn plan_sources(
    store: &dyn AttachmentStore,
    task_id: &str,
    existing: &[TaskAttachment],
    sources: &[String],
) -> Result<Vec<TaskAttachment>, String> {
    let mut candidates = Vec::with_capacity(sources.len());
    for source in sources {
        let file_name = file_name_of(source);
        let size_bytes = store
            .source_size(source)
            .map_err(|e| format!("'{file_name}' cannot be read: {e}"))?;
        candidates.push(AttachmentCandidate {
            file_name,
            size_bytes,
        });
    }
    AttachmentPolicy::plan(task_id, existing, &candidates).map_err(|e| e.to_string())
}

/// Creates a task with images. Every check runs before the first copy, and a failed copy or save
/// removes whatever was copied, so a task never exists half-attached.
pub fn create_task_with_attachments(
    project_repo: &dyn ProjectRepository,
    task_repo: &dyn TaskRepository,
    store: &dyn AttachmentStore,
    input: NewTaskInput,
    sources: &[String],
) -> Result<Task, String> {
    if project_repo.find_by_id(&input.project_id)?.is_none() {
        return Err(format!("project '{}' does not exist", input.project_id));
    }
    let mut task = Task::new(input).map_err(|e| e.to_string())?;
    let planned = plan_sources(store, task.id(), &[], sources)?;

    for (attachment, source) in planned.iter().zip(sources) {
        if let Err(e) = store.store(source, &attachment.stored_path) {
            let _ = store.remove_task(task.id());
            return Err(format!("failed to attach '{}': {e}", attachment.file_name));
        }
    }
    task.attach(planned);
    if let Err(e) = task_repo.save(&task) {
        let _ = store.remove_task(task.id());
        return Err(e);
    }
    Ok(task)
}

/// Adds images to a task that already exists. Everything is checked before the first copy; a
/// failed copy or save removes the files copied by this call and leaves the task as it was.
pub fn add_task_attachments(
    task_repo: &dyn TaskRepository,
    store: &dyn AttachmentStore,
    task_id: &str,
    sources: &[String],
) -> Result<Task, String> {
    let mut task = task_repo
        .find_by_id(task_id)?
        .ok_or_else(|| format!("task '{task_id}' does not exist"))?;
    if sources.is_empty() {
        return Ok(task);
    }
    let planned = plan_sources(store, task_id, task.attachments(), sources)?;

    let mut copied: Vec<&str> = Vec::new();
    for (attachment, source) in planned.iter().zip(sources) {
        if let Err(e) = store.store(source, &attachment.stored_path) {
            for path in copied {
                let _ = store.remove(path);
            }
            return Err(format!("failed to attach '{}': {e}", attachment.file_name));
        }
        copied.push(&attachment.stored_path);
    }
    let stored_paths: Vec<String> = planned.iter().map(|a| a.stored_path.clone()).collect();
    task.attach(planned);
    if let Err(e) = task_repo.save(&task) {
        for path in stored_paths {
            let _ = store.remove(&path);
        }
        return Err(e);
    }
    Ok(task)
}

/// Checks that `sources` could be attached to a task, without copying anything. Used before a
/// slow step (like asking an agent) so a bad image fails fast.
pub fn check_attachable_sources(
    task_repo: &dyn TaskRepository,
    store: &dyn AttachmentStore,
    task_id: Option<&str>,
    sources: &[String],
) -> Result<(), String> {
    if sources.is_empty() {
        return Ok(());
    }
    let existing = match task_id {
        Some(id) => task_repo
            .find_by_id(id)?
            .map(|t| t.attachments().to_vec())
            .unwrap_or_default(),
        None => Vec::new(),
    };
    plan_sources(store, task_id.unwrap_or("pending"), &existing, sources).map(|_| ())
}

/// Removes one image from a task and deletes its file.
pub fn remove_task_attachment(
    task_repo: &dyn TaskRepository,
    store: &dyn AttachmentStore,
    task_id: &str,
    stored_path: &str,
) -> Result<Task, String> {
    let mut task = task_repo
        .find_by_id(task_id)?
        .ok_or_else(|| format!("task '{task_id}' does not exist"))?;
    task.detach(stored_path)
        .ok_or_else(|| format!("task '{task_id}' has no attachment '{stored_path}'"))?;
    task_repo.save(&task)?;
    store.remove(stored_path)?;
    Ok(task)
}

/// Deletes a task together with its session records and image files. A task with a running
/// session is refused: the agent would keep working on something that no longer exists.
pub fn delete_task(
    task_repo: &dyn TaskRepository,
    session_repo: &dyn SessionRepository,
    deleter: &dyn TaskDeleter,
    store: &dyn AttachmentStore,
    task_id: &str,
) -> Result<(), String> {
    let task = task_repo
        .find_by_id(task_id)?
        .ok_or_else(|| format!("task '{task_id}' does not exist"))?;
    let running = session_repo
        .list(Some(task.project_id()))?
        .into_iter()
        .any(|s| s.task_id == task_id && s.status == SessionStatus::Running);
    if running {
        return Err(format!(
            "task '{task_id}' has a running session; end it before deleting the task"
        ));
    }
    deleter.delete(task_id)?;
    store.remove_task(task_id)
}

/// Thumbnail of one stored image for the task detail view.
pub fn read_task_attachment_preview(
    task_repo: &dyn TaskRepository,
    store: &dyn AttachmentStore,
    task_id: &str,
    stored_path: &str,
) -> Result<String, String> {
    let task = task_repo
        .find_by_id(task_id)?
        .ok_or_else(|| format!("task '{task_id}' does not exist"))?;
    let attachment = task
        .attachments()
        .iter()
        .find(|a| a.stored_path == stored_path)
        .ok_or_else(|| format!("task '{task_id}' has no attachment '{stored_path}'"))?;
    let bytes = store.read_stored(stored_path)?;
    Ok(data_url(&attachment.mime_type, &bytes))
}

/// Absolute paths of a task's images, for the agent brief.
pub fn resolve_attachments(store: &dyn AttachmentStore, task: &Task) -> Vec<ResolvedAttachment> {
    task.attachments()
        .iter()
        .map(|a| ResolvedAttachment {
            file_name: a.file_name.clone(),
            mime_type: a.mime_type.clone(),
            path: store.absolute_path(&a.stored_path),
        })
        .collect()
}

/// MIME type for a picked path, when it is an allowed image.
pub fn image_mime_of_path(path: &str) -> Option<&'static str> {
    image_mime_for(&file_name_of(path))
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;
    use crate::domain::attachment::{MAX_ATTACHMENTS_PER_TASK, MAX_ATTACHMENT_BYTES};
    use crate::domain::project::{Project, ProjectKind, ProjectPhase};
    use crate::domain::routing::{ModelEffort, ProviderKind, TaskComplexity};
    use crate::domain::session::{ExecutionMode, SessionRecord};
    use crate::domain::task::{KanbanStatus, TaskPriority};

    #[derive(Default)]
    struct FakeStore {
        sources: HashMap<String, Vec<u8>>,
        stored: Mutex<HashMap<String, Vec<u8>>>,
        fail_store_at: Option<usize>,
        copies: Mutex<usize>,
    }

    impl FakeStore {
        fn with_sources(files: &[(&str, usize)]) -> Self {
            Self {
                sources: files
                    .iter()
                    .map(|(p, n)| (p.to_string(), vec![7u8; *n]))
                    .collect(),
                ..Self::default()
            }
        }
        fn stored_paths(&self) -> Vec<String> {
            let mut keys: Vec<String> = self.stored.lock().unwrap().keys().cloned().collect();
            keys.sort();
            keys
        }
    }

    impl AttachmentStore for FakeStore {
        fn source_size(&self, source_path: &str) -> Result<u64, String> {
            self.sources
                .get(source_path)
                .map(|b| b.len() as u64)
                .ok_or_else(|| "no such file".to_string())
        }
        fn read_source(&self, source_path: &str) -> Result<Vec<u8>, String> {
            self.sources
                .get(source_path)
                .cloned()
                .ok_or_else(|| "no such file".to_string())
        }
        fn store(&self, source_path: &str, stored_path: &str) -> Result<(), String> {
            let mut copies = self.copies.lock().unwrap();
            if self.fail_store_at == Some(*copies) {
                return Err("disk full".into());
            }
            *copies += 1;
            self.stored
                .lock()
                .unwrap()
                .insert(stored_path.to_string(), self.sources[source_path].clone());
            Ok(())
        }
        fn read_stored(&self, stored_path: &str) -> Result<Vec<u8>, String> {
            self.stored
                .lock()
                .unwrap()
                .get(stored_path)
                .cloned()
                .ok_or_else(|| "missing".to_string())
        }
        fn remove(&self, stored_path: &str) -> Result<(), String> {
            self.stored.lock().unwrap().remove(stored_path);
            Ok(())
        }
        fn remove_task(&self, task_id: &str) -> Result<(), String> {
            let prefix = format!("{task_id}/");
            self.stored
                .lock()
                .unwrap()
                .retain(|k, _| !k.starts_with(&prefix));
            Ok(())
        }
        fn absolute_path(&self, stored_path: &str) -> String {
            format!("/data/attachments/{stored_path}")
        }
    }

    struct FakeProjects(bool);
    impl ProjectRepository for FakeProjects {
        fn list(&self) -> Result<Vec<Project>, String> {
            Ok(vec![])
        }
        fn find_by_id(&self, id: &str) -> Result<Option<Project>, String> {
            Ok(self.0.then(|| {
                Project::new(
                    id,
                    "Demo",
                    "~/demo",
                    ProjectKind::GitRepository,
                    ProjectPhase::Prioritized,
                )
                .unwrap()
            }))
        }
        fn save(&self, _project: &Project) -> Result<(), String> {
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakeTasks {
        tasks: Mutex<Vec<Task>>,
        fail_save: bool,
    }
    impl TaskRepository for FakeTasks {
        fn list_all(&self) -> Result<Vec<Task>, String> {
            Ok(self.tasks.lock().unwrap().clone())
        }
        fn list_by_project(&self, _project_id: &str) -> Result<Vec<Task>, String> {
            self.list_all()
        }
        fn find_by_id(&self, id: &str) -> Result<Option<Task>, String> {
            Ok(self
                .tasks
                .lock()
                .unwrap()
                .iter()
                .find(|t| t.id() == id)
                .cloned())
        }
        fn save(&self, task: &Task) -> Result<(), String> {
            if self.fail_save {
                return Err("database is locked".into());
            }
            let mut tasks = self.tasks.lock().unwrap();
            tasks.retain(|t| t.id() != task.id());
            tasks.push(task.clone());
            Ok(())
        }
    }
    impl TaskDeleter for FakeTasks {
        fn delete(&self, task_id: &str) -> Result<(), String> {
            self.tasks.lock().unwrap().retain(|t| t.id() != task_id);
            Ok(())
        }
    }

    #[derive(Default)]
    struct FakeSessions(Vec<SessionRecord>);
    impl SessionRepository for FakeSessions {
        fn list(&self, _project_id: Option<&str>) -> Result<Vec<SessionRecord>, String> {
            Ok(self.0.clone())
        }
        fn find_by_id(&self, _id: &str) -> Result<Option<SessionRecord>, String> {
            Ok(None)
        }
        fn save(&self, _record: &SessionRecord) -> Result<(), String> {
            Ok(())
        }
    }

    fn session(task_id: &str, status: SessionStatus) -> SessionRecord {
        SessionRecord {
            id: format!("s-{task_id}"),
            project_id: "p1".into(),
            task_id: task_id.into(),
            provider_id: "claude".into(),
            provider_name: "Claude".into(),
            provider_kind: ProviderKind::ClaudeCli,
            model: "m".into(),
            effort: ModelEffort::Low,
            mode: ExecutionMode::Conductor,
            status,
            allowed_mcps: vec![],
            estimated_mcp_tokens_saved: 0,
            rtk_enabled: false,
            log_path: String::new(),
            tmux_session: None,
            command_preview: String::new(),
            started_at_unix: 0,
            finished_at_unix: None,
            exit_code: None,
            output_summary: String::new(),
            worktree_path: None,
        }
    }

    fn input(id: &str) -> NewTaskInput {
        NewTaskInput {
            id: id.into(),
            project_id: "p1".into(),
            external_code: None,
            title: "Fix layout".into(),
            description: String::new(),
            status: KanbanStatus::Todo,
            priority: TaskPriority::Medium,
            complexity: TaskComplexity::Standard,
            verification_command: None,
            depends_on: vec![],
            blocked_by: None,
        }
    }

    fn paths(list: &[&str]) -> Vec<String> {
        list.iter().map(|p| p.to_string()).collect()
    }

    #[test]
    fn creates_a_task_and_copies_its_images() {
        let store = FakeStore::with_sources(&[("/drop/a.png", 4), ("/drop/b.jpg", 6)]);
        let tasks = FakeTasks::default();
        let task = create_task_with_attachments(
            &FakeProjects(true),
            &tasks,
            &store,
            input("t1"),
            &paths(&["/drop/a.png", "/drop/b.jpg"]),
        )
        .unwrap();

        assert_eq!(task.attachments().len(), 2);
        assert_eq!(task.attachments()[0].file_name, "a.png");
        assert_eq!(store.stored_paths(), vec!["t1/01-a.png", "t1/02-b.jpg"]);
        let saved = tasks.find_by_id("t1").unwrap().unwrap();
        assert_eq!(saved.attachments(), task.attachments());
    }

    #[test]
    fn creates_a_task_without_images() {
        let store = FakeStore::default();
        let tasks = FakeTasks::default();
        let task =
            create_task_with_attachments(&FakeProjects(true), &tasks, &store, input("t1"), &[])
                .unwrap();
        assert!(task.attachments().is_empty());
        assert!(store.stored_paths().is_empty());
    }

    #[test]
    fn rejects_invalid_images_before_any_side_effect() {
        let store = FakeStore::with_sources(&[
            ("/drop/a.png", 4),
            ("/drop/notes.pdf", 4),
            ("/drop/huge.png", MAX_ATTACHMENT_BYTES as usize + 1),
        ]);
        for (list, message) in [
            (
                vec!["/drop/a.png", "/drop/notes.pdf"],
                "not a supported image",
            ),
            (vec!["/drop/a.png", "/drop/huge.png"], "may not exceed"),
            (vec!["/drop/a.png", "/drop/a.png"], "already attached"),
            (vec!["/drop/a.png", "/drop/gone.png"], "cannot be read"),
        ] {
            let tasks = FakeTasks::default();
            let err = create_task_with_attachments(
                &FakeProjects(true),
                &tasks,
                &store,
                input("t1"),
                &paths(&list),
            )
            .unwrap_err();
            assert!(err.contains(message), "{err}");
            assert!(store.stored_paths().is_empty());
            assert_eq!(*store.copies.lock().unwrap(), 0);
            assert!(tasks.list_all().unwrap().is_empty());
        }
    }

    #[test]
    fn rejects_too_many_images_and_unknown_projects() {
        let files: Vec<(String, usize)> = (0..=MAX_ATTACHMENTS_PER_TASK)
            .map(|i| (format!("/drop/i{i}.png"), i + 1))
            .collect();
        let store = FakeStore::with_sources(
            &files
                .iter()
                .map(|(p, n)| (p.as_str(), *n))
                .collect::<Vec<_>>(),
        );
        let sources: Vec<String> = files.iter().map(|(p, _)| p.clone()).collect();
        let tasks = FakeTasks::default();
        let err = create_task_with_attachments(
            &FakeProjects(true),
            &tasks,
            &store,
            input("t1"),
            &sources,
        )
        .unwrap_err();
        assert!(err.contains("at most"));
        assert!(store.stored_paths().is_empty());

        let err =
            create_task_with_attachments(&FakeProjects(false), &tasks, &store, input("t1"), &[])
                .unwrap_err();
        assert!(err.contains("does not exist"));

        let mut bad = input("t1");
        bad.title = " ".into();
        assert!(
            create_task_with_attachments(&FakeProjects(true), &tasks, &store, bad, &[]).is_err()
        );
    }

    #[test]
    fn leaves_nothing_behind_when_a_copy_fails() {
        let mut store = FakeStore::with_sources(&[("/drop/a.png", 4), ("/drop/b.png", 5)]);
        store.fail_store_at = Some(1);
        let tasks = FakeTasks::default();
        let err = create_task_with_attachments(
            &FakeProjects(true),
            &tasks,
            &store,
            input("t1"),
            &paths(&["/drop/a.png", "/drop/b.png"]),
        )
        .unwrap_err();
        assert!(err.contains("disk full"));
        assert!(err.contains("b.png"));
        assert!(store.stored_paths().is_empty());
        assert!(tasks.list_all().unwrap().is_empty());
    }

    #[test]
    fn leaves_nothing_behind_when_saving_the_task_fails() {
        let store = FakeStore::with_sources(&[("/drop/a.png", 4)]);
        let tasks = FakeTasks {
            fail_save: true,
            ..FakeTasks::default()
        };
        let err = create_task_with_attachments(
            &FakeProjects(true),
            &tasks,
            &store,
            input("t1"),
            &paths(&["/drop/a.png"]),
        )
        .unwrap_err();
        assert!(err.contains("locked"));
        assert!(store.stored_paths().is_empty());
    }

    #[test]
    fn adds_images_to_an_existing_task_and_keeps_the_old_ones() {
        let store = FakeStore::with_sources(&[("/drop/a.png", 4), ("/drop/b.png", 5)]);
        let tasks = FakeTasks::default();
        create_task_with_attachments(
            &FakeProjects(true),
            &tasks,
            &store,
            input("t1"),
            &paths(&["/drop/a.png"]),
        )
        .unwrap();

        let unchanged = add_task_attachments(&tasks, &store, "t1", &[]).unwrap();
        assert_eq!(unchanged.attachments().len(), 1);

        let task = add_task_attachments(&tasks, &store, "t1", &paths(&["/drop/b.png"])).unwrap();
        assert_eq!(task.attachments().len(), 2);
        assert_eq!(store.stored_paths(), vec!["t1/01-a.png", "t1/02-b.png"]);
        assert_eq!(
            tasks.find_by_id("t1").unwrap().unwrap().attachments().len(),
            2
        );

        assert!(
            add_task_attachments(&tasks, &store, "t1", &paths(&["/drop/b.png"]))
                .unwrap_err()
                .contains("already attached")
        );
        assert!(
            add_task_attachments(&tasks, &store, "nope", &paths(&["/drop/b.png"]))
                .unwrap_err()
                .contains("does not exist")
        );
    }

    #[test]
    fn a_failed_add_removes_only_the_files_it_copied() {
        let mut store =
            FakeStore::with_sources(&[("/drop/a.png", 4), ("/drop/b.png", 5), ("/drop/c.png", 6)]);
        let tasks = FakeTasks::default();
        create_task_with_attachments(
            &FakeProjects(true),
            &tasks,
            &store,
            input("t1"),
            &paths(&["/drop/a.png"]),
        )
        .unwrap();
        // Copies so far: 1 (a.png). Fail the third overall, i.e. c.png of this call.
        store.fail_store_at = Some(2);
        let err = add_task_attachments(
            &tasks,
            &store,
            "t1",
            &paths(&["/drop/b.png", "/drop/c.png"]),
        )
        .unwrap_err();
        assert!(err.contains("disk full"));
        assert_eq!(store.stored_paths(), vec!["t1/01-a.png"]);
        assert_eq!(
            tasks.find_by_id("t1").unwrap().unwrap().attachments().len(),
            1
        );

        let failing = FakeTasks {
            fail_save: true,
            ..FakeTasks::default()
        };
        failing
            .tasks
            .lock()
            .unwrap()
            .push(tasks.find_by_id("t1").unwrap().unwrap());
        let ok_store = FakeStore::with_sources(&[("/drop/b.png", 5)]);
        let err =
            add_task_attachments(&failing, &ok_store, "t1", &paths(&["/drop/b.png"])).unwrap_err();
        assert!(err.contains("locked"));
        assert!(ok_store.stored_paths().is_empty());
    }

    #[test]
    fn checks_sources_without_copying_anything() {
        let store = FakeStore::with_sources(&[("/drop/a.png", 4), ("/drop/notes.pdf", 4)]);
        let tasks = FakeTasks::default();
        assert!(check_attachable_sources(&tasks, &store, None, &[]).is_ok());
        assert!(check_attachable_sources(&tasks, &store, None, &paths(&["/drop/a.png"])).is_ok());
        assert!(
            check_attachable_sources(&tasks, &store, None, &paths(&["/drop/notes.pdf"]))
                .unwrap_err()
                .contains("not a supported image")
        );
        assert_eq!(*store.copies.lock().unwrap(), 0);

        create_task_with_attachments(
            &FakeProjects(true),
            &tasks,
            &store,
            input("t1"),
            &paths(&["/drop/a.png"]),
        )
        .unwrap();
        assert!(
            check_attachable_sources(&tasks, &store, Some("t1"), &paths(&["/drop/a.png"]))
                .unwrap_err()
                .contains("already attached")
        );
        assert!(
            check_attachable_sources(&tasks, &store, Some("ghost"), &paths(&["/drop/a.png"]))
                .is_ok()
        );
    }

    #[test]
    fn removes_one_attachment_and_its_file() {
        let store = FakeStore::with_sources(&[("/drop/a.png", 4), ("/drop/b.png", 5)]);
        let tasks = FakeTasks::default();
        create_task_with_attachments(
            &FakeProjects(true),
            &tasks,
            &store,
            input("t1"),
            &paths(&["/drop/a.png", "/drop/b.png"]),
        )
        .unwrap();

        let task = remove_task_attachment(&tasks, &store, "t1", "t1/01-a.png").unwrap();
        assert_eq!(task.attachments().len(), 1);
        assert_eq!(store.stored_paths(), vec!["t1/02-b.png"]);
        assert_eq!(
            tasks.find_by_id("t1").unwrap().unwrap().attachments().len(),
            1
        );

        assert!(remove_task_attachment(&tasks, &store, "t1", "t1/01-a.png")
            .unwrap_err()
            .contains("no attachment"));
        assert!(remove_task_attachment(&tasks, &store, "nope", "x")
            .unwrap_err()
            .contains("does not exist"));
    }

    #[test]
    fn deleting_a_task_removes_its_attachments() {
        let store = FakeStore::with_sources(&[("/drop/a.png", 4)]);
        let tasks = FakeTasks::default();
        create_task_with_attachments(
            &FakeProjects(true),
            &tasks,
            &store,
            input("t1"),
            &paths(&["/drop/a.png"]),
        )
        .unwrap();

        let sessions = FakeSessions(vec![
            session("t1", SessionStatus::Completed),
            session("other", SessionStatus::Running),
        ]);
        delete_task(&tasks, &sessions, &tasks, &store, "t1").unwrap();
        assert!(tasks.find_by_id("t1").unwrap().is_none());
        assert!(store.stored_paths().is_empty());
        assert!(delete_task(&tasks, &sessions, &tasks, &store, "t1")
            .unwrap_err()
            .contains("does not exist"));
    }

    #[test]
    fn refuses_to_delete_a_task_with_a_running_session() {
        let store = FakeStore::with_sources(&[("/drop/a.png", 4)]);
        let tasks = FakeTasks::default();
        create_task_with_attachments(
            &FakeProjects(true),
            &tasks,
            &store,
            input("t1"),
            &paths(&["/drop/a.png"]),
        )
        .unwrap();
        let sessions = FakeSessions(vec![session("t1", SessionStatus::Running)]);

        let err = delete_task(&tasks, &sessions, &tasks, &store, "t1").unwrap_err();
        assert!(err.contains("running session"));
        assert!(tasks.find_by_id("t1").unwrap().is_some());
        assert_eq!(store.stored_paths(), vec!["t1/01-a.png"]);
    }

    #[test]
    fn previews_each_source_independently() {
        let store = FakeStore::with_sources(&[
            ("/drop/a.png", 3),
            ("/drop/notes.pdf", 3),
            ("/drop/huge.png", MAX_ATTACHMENT_BYTES as usize + 1),
        ]);
        let previews = preview_image_sources(
            &store,
            &paths(&[
                "/drop/a.png",
                "/drop/notes.pdf",
                "/drop/huge.png",
                "/drop/gone.png",
            ]),
        );
        assert_eq!(previews[0].error, None);
        assert_eq!(previews[0].file_name, "a.png");
        assert_eq!(previews[0].size_bytes, 3);
        assert!(previews[0]
            .data_url
            .as_deref()
            .unwrap()
            .starts_with("data:image/png;base64,"));
        assert!(previews[1].error.as_deref().unwrap().contains("supported"));
        assert!(previews[1].data_url.is_none());
        assert!(previews[2].error.as_deref().unwrap().contains("exceed"));
        assert!(previews[3]
            .error
            .as_deref()
            .unwrap()
            .contains("cannot be read"));
    }

    #[test]
    fn previews_report_unreadable_content() {
        struct Unreadable;
        impl AttachmentStore for Unreadable {
            fn source_size(&self, _: &str) -> Result<u64, String> {
                Ok(3)
            }
            fn read_source(&self, _: &str) -> Result<Vec<u8>, String> {
                Err("permission denied".into())
            }
            fn store(&self, _: &str, _: &str) -> Result<(), String> {
                Ok(())
            }
            fn read_stored(&self, _: &str) -> Result<Vec<u8>, String> {
                Err("x".into())
            }
            fn remove(&self, _: &str) -> Result<(), String> {
                Ok(())
            }
            fn remove_task(&self, _: &str) -> Result<(), String> {
                Ok(())
            }
            fn absolute_path(&self, p: &str) -> String {
                p.into()
            }
        }
        let previews = preview_image_sources(&Unreadable, &paths(&["/drop/a.png"]));
        assert!(previews[0]
            .error
            .as_deref()
            .unwrap()
            .contains("permission denied"));
    }

    #[test]
    fn reads_stored_previews_and_resolves_absolute_paths() {
        let store = FakeStore::with_sources(&[("/drop/a.png", 3)]);
        let tasks = FakeTasks::default();
        let task = create_task_with_attachments(
            &FakeProjects(true),
            &tasks,
            &store,
            input("t1"),
            &paths(&["/drop/a.png"]),
        )
        .unwrap();

        let url = read_task_attachment_preview(&tasks, &store, "t1", "t1/01-a.png").unwrap();
        assert!(url.starts_with("data:image/png;base64,"));
        assert!(read_task_attachment_preview(&tasks, &store, "t1", "t1/09.png").is_err());
        assert!(read_task_attachment_preview(&tasks, &store, "zz", "t1/01-a.png").is_err());

        let resolved = resolve_attachments(&store, &task);
        assert_eq!(resolved[0].path, "/data/attachments/t1/01-a.png");
        assert_eq!(resolved[0].file_name, "a.png");
        assert_eq!(image_mime_of_path("/x/y.JPG"), Some("image/jpeg"));
        assert_eq!(image_mime_of_path("/x/y.txt"), None);
    }

    #[test]
    fn picks_images_through_the_port() {
        struct Picker(Vec<String>);
        impl ImagePicker for Picker {
            fn pick_images(&self) -> Result<Vec<String>, String> {
                Ok(self.0.clone())
            }
        }
        assert_eq!(
            pick_image_files(&Picker(vec!["/a.png".into()])).unwrap(),
            vec!["/a.png"]
        );
        assert!(pick_image_files(&Picker(vec![])).unwrap().is_empty());
    }
}
