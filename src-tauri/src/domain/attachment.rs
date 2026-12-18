use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Largest single image a task may carry.
pub const MAX_ATTACHMENT_BYTES: u64 = 10 * 1024 * 1024;
/// Most images a single task may carry.
pub const MAX_ATTACHMENTS_PER_TASK: usize = 8;

/// Why an image was refused. Messages are shown to the operator as they are.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AttachmentError {
    #[error("'{file_name}' is not a supported image (use PNG, JPEG, GIF or WebP)")]
    UnsupportedType { file_name: String },
    #[error("'{file_name}' is empty")]
    Empty { file_name: String },
    #[error("'{file_name}' is {size_bytes} bytes; images may not exceed {max_bytes} bytes")]
    TooLarge {
        file_name: String,
        size_bytes: u64,
        max_bytes: u64,
    },
    #[error("a task can have at most {max} images")]
    TooMany { max: usize },
    #[error("'{file_name}' is already attached")]
    Duplicate { file_name: String },
    #[error("task id '{task_id}' cannot name an attachment folder")]
    InvalidTaskId { task_id: String },
}

/// Image kept for a task. `stored_path` is relative to the attachment root
/// (`<task-id>/<NN>-<name>`), never an absolute path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskAttachment {
    pub file_name: String,
    pub mime_type: String,
    pub size_bytes: u64,
    pub stored_path: String,
}

/// A file the operator wants to attach, before it is accepted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachmentCandidate {
    pub file_name: String,
    pub size_bytes: u64,
}

/// Attachment with the absolute location an agent can read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedAttachment {
    pub file_name: String,
    pub mime_type: String,
    pub path: String,
}

/// Final component of a `/`-separated path.
pub fn file_name_of(path: &str) -> String {
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_string()
}

/// MIME type for an allowed image extension (case-insensitive).
pub fn image_mime_for(file_name: &str) -> Option<&'static str> {
    let (_, extension) = file_name.rsplit_once('.')?;
    match extension.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

fn sanitize_component(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Folder name that keeps one task's images (`None` when the id cannot name a folder).
pub fn attachment_folder(task_id: &str) -> Option<String> {
    let trimmed = task_id.trim();
    let folder = sanitize_component(trimmed);
    if trimmed.is_empty() || folder.chars().all(|c| c == '.') {
        None
    } else {
        Some(folder)
    }
}

/// `data:` URL for showing an image in the UI.
pub fn data_url(mime_type: &str, bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = format!("data:{mime_type};base64,");
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(ALPHABET[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

fn same_image(a_name: &str, a_size: u64, b_name: &str, b_size: u64) -> bool {
    a_size == b_size && a_name.eq_ignore_ascii_case(b_name)
}

/// Decides which images a task accepts: type allow-list, size cap, count cap and dedupe.
pub struct AttachmentPolicy;

impl AttachmentPolicy {
    /// Validates `candidates` against the images already on the task and returns the
    /// attachments to store. Nothing is accepted unless every candidate is.
    pub fn plan(
        task_id: &str,
        existing: &[TaskAttachment],
        candidates: &[AttachmentCandidate],
    ) -> Result<Vec<TaskAttachment>, AttachmentError> {
        let folder = attachment_folder(task_id).ok_or_else(|| AttachmentError::InvalidTaskId {
            task_id: task_id.to_string(),
        })?;

        let mut accepted: Vec<TaskAttachment> = Vec::new();
        for candidate in candidates {
            let file_name = candidate.file_name.trim();
            let mime =
                image_mime_for(file_name).ok_or_else(|| AttachmentError::UnsupportedType {
                    file_name: file_name.to_string(),
                })?;
            if candidate.size_bytes == 0 {
                return Err(AttachmentError::Empty {
                    file_name: file_name.to_string(),
                });
            }
            if candidate.size_bytes > MAX_ATTACHMENT_BYTES {
                return Err(AttachmentError::TooLarge {
                    file_name: file_name.to_string(),
                    size_bytes: candidate.size_bytes,
                    max_bytes: MAX_ATTACHMENT_BYTES,
                });
            }
            let duplicate = existing
                .iter()
                .chain(accepted.iter())
                .any(|a| same_image(&a.file_name, a.size_bytes, file_name, candidate.size_bytes));
            if duplicate {
                return Err(AttachmentError::Duplicate {
                    file_name: file_name.to_string(),
                });
            }
            if existing.len() + accepted.len() >= MAX_ATTACHMENTS_PER_TASK {
                return Err(AttachmentError::TooMany {
                    max: MAX_ATTACHMENTS_PER_TASK,
                });
            }

            let safe_name = sanitize_component(file_name);
            let mut ordinal = existing.len() + accepted.len() + 1;
            let stored_path = loop {
                let path = format!("{folder}/{ordinal:02}-{safe_name}");
                let taken = existing
                    .iter()
                    .chain(accepted.iter())
                    .any(|a| a.stored_path == path);
                if !taken {
                    break path;
                }
                ordinal += 1;
            };
            accepted.push(TaskAttachment {
                file_name: file_name.to_string(),
                mime_type: mime.to_string(),
                size_bytes: candidate.size_bytes,
                stored_path,
            });
        }
        Ok(accepted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(name: &str, size: u64) -> AttachmentCandidate {
        AttachmentCandidate {
            file_name: name.into(),
            size_bytes: size,
        }
    }

    #[test]
    fn names_the_last_path_component() {
        assert_eq!(file_name_of("/a/b/shot.png"), "shot.png");
        assert_eq!(file_name_of("shot.png"), "shot.png");
        assert_eq!(file_name_of("/a/b/"), "b");
        assert_eq!(file_name_of(""), "");
    }

    #[test]
    fn maps_allowed_extensions_to_mime_types_ignoring_case() {
        assert_eq!(image_mime_for("a.PNG"), Some("image/png"));
        assert_eq!(image_mime_for("a.jpg"), Some("image/jpeg"));
        assert_eq!(image_mime_for("a.JPEG"), Some("image/jpeg"));
        assert_eq!(image_mime_for("a.gif"), Some("image/gif"));
        assert_eq!(image_mime_for("a.webp"), Some("image/webp"));
        assert_eq!(image_mime_for("a.svg"), None);
        assert_eq!(image_mime_for("png"), None);
    }

    #[test]
    fn accepts_valid_images_with_relative_sanitized_stored_paths() {
        let plan = AttachmentPolicy::plan(
            "t1",
            &[],
            &[candidate("My shot.png", 10), candidate("b.webp", 20)],
        )
        .unwrap();
        assert_eq!(plan.len(), 2);
        assert_eq!(plan[0].file_name, "My shot.png");
        assert_eq!(plan[0].mime_type, "image/png");
        assert_eq!(plan[0].stored_path, "t1/01-My_shot.png");
        assert_eq!(plan[1].stored_path, "t1/02-b.webp");
        assert!(!plan[0].stored_path.starts_with('/'));
    }

    #[test]
    fn rejects_unsupported_types_empty_and_oversized_files() {
        assert_eq!(
            AttachmentPolicy::plan("t1", &[], &[candidate("a.pdf", 5)]),
            Err(AttachmentError::UnsupportedType {
                file_name: "a.pdf".into()
            })
        );
        assert_eq!(
            AttachmentPolicy::plan("t1", &[], &[candidate("a.png", 0)]),
            Err(AttachmentError::Empty {
                file_name: "a.png".into()
            })
        );
        let too_big =
            AttachmentPolicy::plan("t1", &[], &[candidate("a.png", MAX_ATTACHMENT_BYTES + 1)])
                .unwrap_err();
        assert!(matches!(too_big, AttachmentError::TooLarge { .. }));
        assert!(too_big.to_string().contains("a.png"));
        assert!(
            AttachmentPolicy::plan("t1", &[], &[candidate("a.png", MAX_ATTACHMENT_BYTES)]).is_ok()
        );
    }

    #[test]
    fn enforces_the_count_cap_across_existing_and_new_images() {
        let many: Vec<_> = (0..MAX_ATTACHMENTS_PER_TASK)
            .map(|i| candidate(&format!("i{i}.png"), 1))
            .collect();
        let full = AttachmentPolicy::plan("t1", &[], &many).unwrap();
        assert_eq!(full.len(), MAX_ATTACHMENTS_PER_TASK);

        assert_eq!(
            AttachmentPolicy::plan("t1", &full, &[candidate("extra.png", 1)]),
            Err(AttachmentError::TooMany {
                max: MAX_ATTACHMENTS_PER_TASK
            })
        );
        let mut over = many;
        over.push(candidate("extra.png", 1));
        assert!(matches!(
            AttachmentPolicy::plan("t1", &[], &over),
            Err(AttachmentError::TooMany { .. })
        ));
    }

    #[test]
    fn rejects_duplicates_within_the_batch_and_against_existing_images() {
        assert_eq!(
            AttachmentPolicy::plan("t1", &[], &[candidate("a.png", 5), candidate("A.PNG", 5)]),
            Err(AttachmentError::Duplicate {
                file_name: "A.PNG".into()
            })
        );
        let existing = AttachmentPolicy::plan("t1", &[], &[candidate("a.png", 5)]).unwrap();
        assert!(matches!(
            AttachmentPolicy::plan("t1", &existing, &[candidate("a.png", 5)]),
            Err(AttachmentError::Duplicate { .. })
        ));
        // Same name with different content is a different image.
        assert!(AttachmentPolicy::plan("t1", &existing, &[candidate("a.png", 6)]).is_ok());
    }

    #[test]
    fn keeps_stored_paths_unique_after_a_removal() {
        let two =
            AttachmentPolicy::plan("t1", &[], &[candidate("a.png", 1), candidate("a.png", 2)])
                .unwrap();
        // Dropping the first leaves "02-a.png"; a new "a.png" must not reuse that path.
        let remaining = vec![two[1].clone()];
        let added = AttachmentPolicy::plan("t1", &remaining, &[candidate("a.png", 3)]).unwrap();
        assert_eq!(added[0].stored_path, "t1/03-a.png");
        assert_ne!(added[0].stored_path, remaining[0].stored_path);
    }

    #[test]
    fn encodes_data_urls_with_padding() {
        assert_eq!(data_url("image/png", b""), "data:image/png;base64,");
        assert_eq!(data_url("image/png", b"M"), "data:image/png;base64,TQ==");
        assert_eq!(data_url("image/png", b"Ma"), "data:image/png;base64,TWE=");
        assert_eq!(data_url("image/png", b"Man"), "data:image/png;base64,TWFu");
        assert_eq!(
            data_url("image/gif", &[0xff, 0xfe, 0xfd, 0x00]),
            "data:image/gif;base64,//79AA=="
        );
    }

    #[test]
    fn names_the_attachment_folder_of_a_task() {
        assert_eq!(attachment_folder(" t 1 ").as_deref(), Some("t_1"));
        assert_eq!(attachment_folder(".."), None);
        assert_eq!(attachment_folder(""), None);
    }

    #[test]
    fn rejects_task_ids_that_cannot_name_a_folder() {
        for bad in ["", "  ", "..", "."] {
            assert!(matches!(
                AttachmentPolicy::plan(bad, &[], &[candidate("a.png", 1)]),
                Err(AttachmentError::InvalidTaskId { .. })
            ));
        }
        let plan = AttachmentPolicy::plan("../etc", &[], &[candidate("a.png", 1)]).unwrap();
        assert_eq!(plan[0].stored_path, ".._etc/01-a.png");
        assert!(!plan[0].stored_path.contains("../"));
    }
}
