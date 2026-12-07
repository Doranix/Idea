pub mod nodes;
pub mod search;

use std::path::Path;

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension, Row};
use uuid::Uuid;

use crate::db;
use crate::error::{PmError, PmResult};
use crate::models::{DeletedStepUndo, Node, NodeType};

/// Headless entry point to all domain operations on a single SQLite profile database.
///
/// Designed for direct reuse by `pm_ui`, future CLI/Synevia tools, and Universal Assistant «Життя».
pub struct ProjectManager {
    pub(crate) conn: Connection,
    pub(crate) last_deleted_step: Option<DeletedStepUndo>,
}

impl ProjectManager {
    /// Opens a file-backed SQLite profile database, enforcing WAL, foreign keys, and migrations.
    pub fn open_file(path: &Path) -> PmResult<Self> {
        let conn = db::open_file(path)?;
        Ok(Self {
            conn,
            last_deleted_step: None,
        })
    }

    /// Opens an isolated in-memory SQLite database (ideal for tests and ephemeral workspaces).
    pub fn open_in_memory() -> PmResult<Self> {
        let conn = db::open_in_memory()?;
        Ok(Self {
            conn,
            last_deleted_step: None,
        })
    }

    /// Creates a WAL-safe backup of the currently open database at `dest_path`.
    pub fn backup_to(&self, dest_path: &Path) -> PmResult<()> {
        db::backup_connection_to(&self.conn, dest_path)
    }

    /// Returns whether an atomic step deletion can currently be undone.
    pub fn has_undo_step(&self) -> bool {
        self.last_deleted_step.is_some()
    }

    /// Returns the title of the step currently in the single-level Undo buffer, if any.
    pub fn undo_step_title(&self) -> Option<&str> {
        self.last_deleted_step
            .as_ref()
            .map(|u| u.node.title.as_str())
    }

    pub(crate) fn clear_undo(&mut self) {
        self.last_deleted_step = None;
    }

    /// Walks up `parent_id` to find the nearest enclosing `Project` node (including `node_id` itself).
    pub(crate) fn find_owning_project_id(&self, node_id: Uuid) -> PmResult<Option<Uuid>> {
        let res: Option<String> = self
            .conn
            .query_row(
                "WITH RECURSIVE anc(id, parent_id, node_type, depth) AS (
                    SELECT id, parent_id, node_type, 0 FROM nodes WHERE id = ?1
                    UNION ALL
                    SELECT n.id, n.parent_id, n.node_type, a.depth + 1
                    FROM nodes n
                    JOIN anc a ON n.id = a.parent_id
                 )
                 SELECT id FROM anc WHERE node_type = 'project' ORDER BY depth ASC LIMIT 1",
                [node_id.to_string()],
                |row| row.get(0),
            )
            .optional()?;
        match res {
            Some(s) => Ok(Some(parse_uuid(&s)?)),
            None => Ok(None),
        }
    }
}

pub(crate) fn parse_uuid(raw: &str) -> PmResult<Uuid> {
    Uuid::parse_str(raw).map_err(|e| PmError::Validation(format!("Невалідний UUID '{raw}': {e}")))
}

pub(crate) fn parse_dt(raw: &str) -> PmResult<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|e| PmError::Validation(format!("Невалідна дата '{raw}': {e}")))
}

/// Canonical SELECT column list matching `row_to_node`.
pub(crate) const NODE_SELECT_COLS: &str =
    "id, parent_id, node_type, title, short_description, is_completed, position_rank, turn_id, created_at, updated_at";

pub(crate) fn row_to_node(row: &Row<'_>) -> rusqlite::Result<Node> {
    let id_str: String = row.get(0)?;
    let parent_str: Option<String> = row.get(1)?;
    let node_type_str: String = row.get(2)?;
    let title: String = row.get(3)?;
    let short_description: String = row.get(4)?;
    let is_completed: i64 = row.get(5)?;
    let position_rank: f64 = row.get(6)?;
    let turn_str: Option<String> = row.get(7)?;
    let created_str: String = row.get(8)?;
    let updated_str: String = row.get(9)?;

    let id = Uuid::parse_str(&id_str)
        .map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e)))?;
    let parent_id = match parent_str {
        Some(p) => Some(Uuid::parse_str(&p).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, Box::new(e))
        })?),
        None => None,
    };
    let node_type = NodeType::from_db(&node_type_str).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(2, rusqlite::types::Type::Text, Box::new(e))
    })?;
    let turn_id = match turn_str {
        Some(t) => Some(Uuid::parse_str(&t).map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(7, rusqlite::types::Type::Text, Box::new(e))
        })?),
        None => None,
    };
    let created_at = DateTime::parse_from_rfc3339(&created_str)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(8, rusqlite::types::Type::Text, Box::new(e))
        })?;
    let updated_at = DateTime::parse_from_rfc3339(&updated_str)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|e| {
            rusqlite::Error::FromSqlConversionFailure(9, rusqlite::types::Type::Text, Box::new(e))
        })?;

    Ok(Node {
        id,
        parent_id,
        node_type,
        title,
        short_description,
        is_completed: is_completed != 0,
        position_rank,
        turn_id,
        created_at,
        updated_at,
    })
}
