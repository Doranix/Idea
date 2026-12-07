mod analysis;
mod aspects;
mod passport;
mod turns;

use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{PmError, PmResult};
use crate::manager::ProjectManager;
use crate::manager::search::{collect_evolution_search_body, delete_doc, upsert_doc};
use crate::models::{Node, SearchDocKind, TreeRow};


// ============================================================================
// Domain Models — Aspects, Question Pool, Turns, Analogues, Dilemmas, Passport
// ============================================================================

/// Editable aspect definition stored in SQLite (7 built-in + unlimited custom/Synevia).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AspectDefinition {
    pub key: String,
    pub title: String,
    /// Human-language contrast criterion shown in selector & tooltip (NOT in Passport).
    pub hint: String,
    /// Familiar anchor examples from user's ecosystem (e.g. "Xenor, Віра, Документи").
    pub anchor_example: String,
    /// Hex color for bubble nerves & aspect badge (e.g. "#9C84E8").
    pub color_hex: String,
    pub is_builtin: bool,
    pub sort_order: i32,
}

fn default_min_words() -> u8 {
    6
}

fn default_question_scope() -> String {
    "idea".to_string()
}

/// A single question belonging to an aspect's unpacking pool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AspectQuestion {
    pub id: String,
    pub aspect_key: String,
    pub question_key: String,
    /// Clean short heading used when this answer is synthesized into Passport Block 2.
    pub passport_label: String,
    /// Conversational prompt shown inside Fog of War.
    pub prompt: String,
    pub placeholder: String,
    /// `1` = core anchor (shown immediately), `2` = deeper dive (shown on demand).
    pub tier: u8,
    pub sort_order: i32,
    /// Semantic deduplication slot (prevents duplicate Wave-1 questions on hybrid aspects).
    #[serde(default)]
    pub topic_group: String,
    /// Editable warm follow-up prompt used by the local Depth Challenger.
    #[serde(default)]
    pub followup_prompt: String,
    /// Soft minimum word hint before the Depth Challenger marks the answer concrete.
    #[serde(default = "default_min_words")]
    pub min_words: u8,
    /// Scope tag (`"idea"` | `"turn"` | `"stress"` | `"tech"`).
    #[serde(default = "default_question_scope")]
    pub question_scope: String,
}

/// Universal aspect-agnostic answer stored in `idea_answers`.
/// Survives aspect switches and supports future custom / AI (Synevia) questions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdeaAnswer {
    pub project_id: Uuid,
    pub question_key: String,
    pub aspect_key: String,
    pub passport_label: String,
    pub question_prompt: String,
    pub answer_text: String,
    pub updated_at: DateTime<Utc>,
}

/// Composed question item ready for the UI's Fog-of-War unpacking flow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PoolQuestionItem {
    pub question_key: String,
    pub aspect_key: String,
    pub aspect_title: String,
    pub aspect_color_hex: String,
    pub passport_label: String,
    pub prompt: String,
    pub placeholder: String,
    pub tier: u8,
    #[serde(default)]
    pub topic_group: String,
    #[serde(default)]
    pub followup_prompt: String,
    #[serde(default = "default_min_words")]
    pub min_words: u8,
    #[serde(default = "default_question_scope")]
    pub question_scope: String,
    pub answer_text: String,
    /// True if the answer belongs to an aspect no longer attached (preserved safely).
    pub is_preserved_history: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnStatus {
    Active,
    Completed,
}

impl TurnStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Completed => "completed",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "completed" | "released" => Self::Completed,
            _ => Self::Active,
        }
    }

    pub fn label_uk(self) -> &'static str {
        match self {
            Self::Active => "В роботі",
            Self::Completed => "Ожило",
        }
    }
}

/// An evolution turn ("Виток") — ideas evolve across turns with warm solo-creator markers:
/// - `alive_criteria`: «Як зрозумію, що воно ожило?»
/// - `version_tag`: optional release label (e.g. `v0.1`, `v1.0`)
/// - `resume_note`: «На чому я зупинився?» (instant context return after a break)
/// - `focus_step_id`: optional single highlighted step («Фокус на сьогодні»)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdeaTurn {
    pub id: Uuid,
    pub project_id: Uuid,
    pub turn_number: u32,
    pub title: String,
    pub goal: String,
    pub status: TurnStatus,
    pub summary: String,
    pub alive_criteria: String,
    pub version_tag: String,
    pub resume_note: String,
    pub focus_step_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

/// Reference analogue dissection ("Беру собі / Відсікаю / Моя фішка").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdeaAnalogue {
    pub id: Uuid,
    pub project_id: Uuid,
    pub name: String,
    pub take_good: String,
    pub reject_bad: String,
    pub my_edge: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContourKind {
    Capability,
    Taboo,
    Edge,
}

impl ContourKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Capability => "capability",
            Self::Taboo => "taboo",
            Self::Edge => "edge",
        }
    }

    pub fn from_db(s: &str) -> PmResult<Self> {
        match s {
            "capability" => Ok(Self::Capability),
            "taboo" => Ok(Self::Taboo),
            "edge" => Ok(Self::Edge),
            other => Err(PmError::Validation(format!(
                "Невідомий тип елемента контуру: {other}"
            ))),
        }
    }

    pub fn label_uk(self) -> &'static str {
        match self {
            Self::Capability => "Вміє",
            Self::Taboo => "Принципово НЕ робить",
            Self::Edge => "Моя фішка",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContourBucket {
    #[default]
    ActiveTurn,
    Future,
}

impl ContourBucket {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ActiveTurn => "active_turn",
            Self::Future => "future",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "future" => Self::Future,
            _ => Self::ActiveTurn,
        }
    }

    pub fn label_uk(self) -> &'static str {
        match self {
            Self::ActiveTurn => "Беру зараз",
            Self::Future => "На майбутнє",
        }
    }
}

/// An item in the Capability Contour (Block 3 of the Passport).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContourItem {
    pub id: Uuid,
    pub project_id: Uuid,
    pub turn_id: Option<Uuid>,
    pub kind: ContourKind,
    pub bucket: ContourBucket,
    pub text: String,
    pub source_analogue_id: Option<Uuid>,
    pub linked_step_id: Option<Uuid>,
    /// True automatically once `linked_step_id` is checked off as completed.
    pub linked_step_completed: bool,
    pub created_at: DateTime<Utc>,
}

pub(super) fn default_option_id() -> String {
    Uuid::now_v7().simple().to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DilemmaOption {
    #[serde(default = "default_option_id")]
    pub id: String,
    pub label: String,
    pub pros: String,
    pub cost: String,
}

impl DilemmaOption {
    pub fn new(label: impl Into<String>, pros: impl Into<String>, cost: impl Into<String>) -> Self {
        Self {
            id: default_option_id(),
            label: label.into(),
            pros: pros.into(),
            cost: cost.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DilemmaStatus {
    Open,
    Resolved,
}

impl DilemmaStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Resolved => "resolved",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "resolved" => Self::Resolved,
            _ => Self::Open,
        }
    }
}

/// A fork in the road ("А чи Б?") — starts Open and resolves into a Decision with stable option ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdeaDilemma {
    pub id: Uuid,
    pub project_id: Uuid,
    pub turn_id: Option<Uuid>,
    pub question: String,
    pub options: Vec<DilemmaOption>,
    pub status: DilemmaStatus,
    pub chosen_option_id: String,
    pub chosen_option: String,
    pub rationale: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Preview shown before marking a Turn as «Ожило!» (never blocks, informs gently).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TurnReleasePreview {
    pub turn_number: u32,
    pub completed_steps: usize,
    pub unfinished_steps: usize,
    pub open_dilemmas: usize,
}

/// Live 4-signal Clarity Radar for Block 1 of the Passport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ClarityRadar {
    pub core_answered: usize,
    pub core_total: usize,
    pub capabilities_count: usize,
    pub taboos_count: usize,
    pub open_dilemmas_count: usize,
    pub resolved_dilemmas_count: usize,
    pub active_steps_done: usize,
    pub active_steps_total: usize,
}

/// Summary of a completed evolution turn for Block 6 (Chronicle).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnChronicle {
    pub turn: IdeaTurn,
    pub steps_done: usize,
    pub steps_total: usize,
    pub decisions_count: usize,
    pub capabilities_count: usize,
}

/// Auto-assembled 6-block Idea Passport + live Clarity Radar + local Mentor hints.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IdeaPassportView {
    pub project: Node,
    pub aspects: Vec<AspectDefinition>,
    pub clarity: ClarityRadar,
    /// Block 2: Core anchors dynamically gathered from non-empty answers.
    pub core_anchors: Vec<IdeaAnswer>,
    /// Block 3: Capability contour.
    pub capabilities: Vec<ContourItem>,
    pub taboos: Vec<ContourItem>,
    pub edges: Vec<ContourItem>,
    pub analogues: Vec<IdeaAnalogue>,
    /// Block 4: Locked-in decisions + open dilemmas.
    pub resolved_dilemmas: Vec<IdeaDilemma>,
    pub open_dilemmas: Vec<IdeaDilemma>,
    /// Block 5: Active evolution turn + its hierarchical tree (Goals + Steps) and flat steps list.
    pub active_turn: IdeaTurn,
    pub active_turn_tree: Vec<TreeRow>,
    pub active_turn_steps: Vec<Node>,
    /// Block 6: Completed turns chronicle.
    pub completed_turns: Vec<TurnChronicle>,
    /// Smart local mentor suggestions.
    pub mentor_hints: Vec<String>,
    /// Domain richness score driving visual "nerve" growth in UI space (0..=14).
    pub nerve_power: u32,
}

/// Lightweight per-bubble metadata for the floating space renderer (zero UI coordinates here).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BubbleSpaceSummary {
    pub project_id: Uuid,
    pub title: String,
    pub aspect_keys: Vec<String>,
    pub primary_aspect_title: Option<String>,
    pub primary_color_hex: Option<String>,
    pub active_turn_number: u32,
    pub completed_turns_count: u32,
    pub nerve_power: u32,
    pub clarity: ClarityRadar,
}

/// Seeds or synchronizes the built-in 7 aspects and 54-question v2 catalog idempotently.
pub fn seed_default_aspects(conn: &Connection) -> PmResult<()> {
    crate::catalog::sync_builtin_catalog(conn)
}

// ============================================================================


impl ProjectManager {
    pub(super) fn reindex_project_evolution_fts(&self, project_id: Uuid) -> PmResult<()> {
        reindex_project_evolution_fts_in(&self.conn, project_id)
    }
}

pub(super) fn reindex_project_evolution_fts_in(
    conn: &Connection,
    project_id: Uuid,
) -> PmResult<()> {
    let title: Option<String> = conn
        .query_row(
            "SELECT title FROM nodes WHERE id = ?1",
            [project_id.to_string()],
            |r| r.get(0),
        )
        .optional()?;
    let Some(title) = title else {
        let _ = delete_doc(conn, project_id, SearchDocKind::IdeaEvolution);
        return Ok(());
    };
    let body = collect_evolution_search_body(conn, &project_id.to_string())?;
    upsert_doc(
        conn,
        project_id,
        SearchDocKind::IdeaEvolution,
        Some(project_id),
        &title,
        &body,
    )?;
    Ok(())
}


pub(super) fn compute_nerve_power(
    anchors: usize,
    contour_items: usize,
    analogues: usize,
    resolved_dilemmas: usize,
    completed_turns: usize,
    steps_done: usize,
) -> u32 {
    let raw = anchors
        + (contour_items / 2)
        + analogues
        + resolved_dilemmas * 2
        + completed_turns * 3
        + (steps_done / 2);
    (raw as u32).min(14)
}
