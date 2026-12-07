use std::path::PathBuf;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{PmError, PmResult};

/// Universal tree node type (`Project` = Idea, `Milestone` = Goal, `Step` = Atomic Action).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeType {
    Project,
    Milestone,
    Step,
}

impl NodeType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::Milestone => "milestone",
            Self::Step => "step",
        }
    }

    pub fn from_db(s: &str) -> PmResult<Self> {
        match s {
            "project" => Ok(Self::Project),
            "milestone" => Ok(Self::Milestone),
            "step" => Ok(Self::Step),
            other => Err(PmError::Validation(format!(
                "Невідомий тип вузла в БД: {other}"
            ))),
        }
    }

    pub fn label_uk(self) -> &'static str {
        match self {
            Self::Project => "Ідея",
            Self::Milestone => "Ціль",
            Self::Step => "Крок",
        }
    }

    /// Hierarchy matrix (`parent -> child`):
    /// - `None` (root): only `Project` (top-level Idea)
    /// - `Some(Project)` | `Some(Milestone)`: `Project | Milestone | Step`
    /// - `Some(Step)`: forbidden (terminal leaf)
    pub fn can_have_child(parent: Option<NodeType>, child: NodeType) -> bool {
        match parent {
            None => matches!(child, NodeType::Project),
            Some(NodeType::Project) | Some(NodeType::Milestone) => true,
            Some(NodeType::Step) => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: Uuid,
    pub parent_id: Option<Uuid>,
    pub node_type: NodeType,
    pub title: String,
    pub short_description: String,
    pub is_completed: bool,
    pub position_rank: f64,
    pub turn_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Progress rollup across a node's entire subtree.
/// `total == 0` yields `ratio() == None` (displayed as "—", not 0% or 100%).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Progress {
    pub completed: u32,
    pub total: u32,
}

impl Progress {
    pub fn ratio(self) -> Option<f32> {
        if self.total == 0 {
            None
        } else {
            Some(self.completed as f32 / self.total as f32)
        }
    }

    pub fn percentage(self) -> Option<u8> {
        self.ratio().map(|r| (r * 100.0).round().clamp(0.0, 100.0) as u8)
    }

    pub fn display_short(self) -> String {
        match self.percentage() {
            Some(pct) => format!("{pct}% ({}/{})", self.completed, self.total),
            None => "—".to_string(),
        }
    }
}

/// Insert position among siblings for manual `position_rank` ordering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InsertPosition {
    First,
    Last,
    After(Uuid),
    Before(Uuid),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeleteStrategy {
    DeleteWithChildren,
    PromoteChildren,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeleteImpact {
    pub node_id: Uuid,
    pub node_type: NodeType,
    pub direct_children: usize,
    pub total_descendants: usize,
    pub can_promote: bool,
    pub promote_block_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeletedStepUndo {
    pub node: Node,
}

/// Flattened tree item inside an idea's execution hierarchy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TreeRow {
    pub node: Node,
    pub depth: usize,
    pub progress: Progress,
    pub child_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SearchDocKind {
    Node,
    IdeaEvolution,
}

impl SearchDocKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Node => "node",
            Self::IdeaEvolution => "idea_evolution",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "idea_evolution" | "passport" => Self::IdeaEvolution,
            _ => Self::Node,
        }
    }

    pub fn label_uk(self) -> &'static str {
        match self {
            Self::Node => "Вузол",
            Self::IdeaEvolution => "Паспорт ідеї",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchHit {
    pub doc_id: Uuid,
    pub kind: SearchDocKind,
    pub project_id: Option<Uuid>,
    pub title: String,
    pub snippet: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttachMode {
    Copy,
    Link,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProfileAvailability {
    Available,
    MissingFile,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileEntry {
    pub id: Uuid,
    pub name: String,
    pub db_path: PathBuf,
    pub is_external_link: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileInfo {
    pub entry: ProfileEntry,
    pub availability: ProfileAvailability,
    pub is_active: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarkdownImportReport {
    pub projects_created: usize,
    pub milestones_created: usize,
    pub steps_created: usize,
    pub warnings: Vec<String>,
}
