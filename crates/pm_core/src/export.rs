use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{PmError, PmResult};
use crate::evolution::{
    AspectDefinition, AspectQuestion, ContourBucket, ContourItem, ContourKind, DilemmaOption,
    DilemmaStatus, IdeaAnalogue, IdeaAnswer, IdeaDilemma, IdeaTurn, TurnStatus,
};
use crate::manager::search::rebuild_search_index_tx;
use crate::manager::{ProjectManager, parse_dt, parse_uuid, row_to_node};
use crate::models::{Node, NodeType};

pub const SNAPSHOT_FORMAT: &str = "idea-space-snapshot";
pub const SNAPSHOT_VERSION: u32 = 2;

/// Link attaching an aspect definition to an idea with explicit display priority.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectAspectLink {
    pub project_id: Uuid,
    pub aspect_key: String,
    pub position: i32,
    pub created_at: DateTime<Utc>,
}

/// Complete, 100% lossless JSON v2 snapshot of an entire «Ідея» workspace profile.
///
/// Designed for cross-machine transfer, offline archiving, and seamless integration into
/// the Universal Assistant «Життя» ecosystem.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpaceSnapshot {
    pub format: String,
    pub version: u32,
    pub exported_at: DateTime<Utc>,
    pub ideas_count: usize,
    pub aspects_count: usize,
    pub aspects: Vec<AspectDefinition>,
    pub aspect_questions: Vec<AspectQuestion>,
    pub nodes: Vec<Node>,
    pub project_aspects: Vec<ProjectAspectLink>,
    pub turns: Vec<IdeaTurn>,
    pub answers: Vec<IdeaAnswer>,
    pub analogues: Vec<IdeaAnalogue>,
    pub contour_items: Vec<ContourItem>,
    pub dilemmas: Vec<IdeaDilemma>,
}

/// Summary report returned after importing a JSON v2 snapshot.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct JsonImportReport {
    pub aspects_upserted: usize,
    pub questions_upserted: usize,
    pub ideas_imported: usize,
    pub ideas_skipped_existing: usize,
    pub nodes_imported: usize,
    pub turns_imported: usize,
    pub answers_imported: usize,
    pub analogues_imported: usize,
    pub contour_items_imported: usize,
    pub dilemmas_imported: usize,
}

/// Actionable developer starter kit synthesized from an Idea's live Passport (`SPEC.md` + `TASKS.md`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdeaStarterKit {
    pub spec_md: String,
    pub tasks_md: String,
}

impl ProjectManager {
    /// Captures a 100% lossless in-memory snapshot of the active profile (pure read-only `&self`).
    pub fn export_snapshot(&self) -> PmResult<SpaceSnapshot> {
        let aspects = self.list_aspects()?;

        // All aspect questions across all definitions
        let aspect_questions = {
            let mut stmt = self.conn.prepare(
                "SELECT id, aspect_key, question_key, passport_label, prompt, placeholder,
                        tier, sort_order, topic_group, followup_prompt, min_words, question_scope
                 FROM aspect_questions
                 ORDER BY aspect_key ASC, tier ASC, sort_order ASC, id ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(AspectQuestion {
                    id: row.get(0)?,
                    aspect_key: row.get(1)?,
                    question_key: row.get(2)?,
                    passport_label: row.get(3)?,
                    prompt: row.get(4)?,
                    placeholder: row.get(5)?,
                    tier: row.get::<_, i64>(6)?.clamp(1, 2) as u8,
                    sort_order: row.get(7)?,
                    topic_group: row.get(8)?,
                    followup_prompt: row.get(9)?,
                    min_words: row.get::<_, i64>(10)?.clamp(1, 50) as u8,
                    question_scope: row.get(11)?,
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };

        // All nodes in guaranteed topological order (parents before children)
        let nodes = {
            let mut stmt = self.conn.prepare(
                "WITH RECURSIVE ordered(id, depth) AS (
                    SELECT id, 0 FROM nodes WHERE parent_id IS NULL
                    UNION ALL
                    SELECT n.id, o.depth + 1
                    FROM nodes n
                    JOIN ordered o ON n.parent_id = o.id
                 )
                 SELECT n.id, n.parent_id, n.node_type, n.title, n.short_description,
                        n.is_completed, n.position_rank, n.turn_id, n.created_at, n.updated_at
                 FROM nodes n
                 JOIN ordered o ON o.id = n.id
                 ORDER BY o.depth ASC, n.position_rank ASC, n.created_at ASC, n.id ASC",
            )?;
            let rows = stmt.query_map([], row_to_node)?;
            rows.collect::<Result<Vec<_>, _>>()?
        };

        // All project-aspect links
        let project_aspects = {
            let mut stmt = self.conn.prepare(
                "SELECT project_id, aspect_key, position, created_at
                 FROM project_aspects
                 ORDER BY project_id ASC, position ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i32>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })?;
            let mut out = Vec::new();
            for r in rows {
                let (pid, key, pos, cr) = r?;
                out.push(ProjectAspectLink {
                    project_id: parse_uuid(&pid)?,
                    aspect_key: key,
                    position: pos,
                    created_at: parse_dt(&cr)?,
                });
            }
            out
        };

        // All evolution turns
        let turns = {
            let mut stmt = self.conn.prepare(
                "SELECT id, project_id, turn_number, title, goal, status, summary,
                        alive_criteria, version_tag, resume_note, focus_step_id,
                        created_at, completed_at
                 FROM idea_turns
                 ORDER BY project_id ASC, turn_number ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, String>(8)?,
                    row.get::<_, String>(9)?,
                    row.get::<_, Option<String>>(10)?,
                    row.get::<_, String>(11)?,
                    row.get::<_, Option<String>>(12)?,
                ))
            })?;
            let mut out = Vec::new();
            for r in rows {
                let (
                    id,
                    pid,
                    num,
                    title,
                    goal,
                    status,
                    summary,
                    alive_criteria,
                    version_tag,
                    resume_note,
                    focus_step,
                    created,
                    completed,
                ) = r?;
                out.push(IdeaTurn {
                    id: parse_uuid(&id)?,
                    project_id: parse_uuid(&pid)?,
                    turn_number: num.max(1) as u32,
                    title,
                    goal,
                    status: TurnStatus::from_db(&status),
                    summary,
                    alive_criteria,
                    version_tag,
                    resume_note,
                    focus_step_id: focus_step.as_deref().map(parse_uuid).transpose()?,
                    created_at: parse_dt(&created)?,
                    completed_at: completed.as_deref().map(parse_dt).transpose()?,
                });
            }
            out
        };

        // All answers
        let answers = {
            let mut stmt = self.conn.prepare(
                "SELECT project_id, question_key, aspect_key, passport_label, question_prompt,
                        answer_text, updated_at
                 FROM idea_answers
                 ORDER BY project_id ASC, question_key ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                ))
            })?;
            let mut out = Vec::new();
            for r in rows {
                let (pid, qk, ak, lbl, pr, ans, up) = r?;
                out.push(IdeaAnswer {
                    project_id: parse_uuid(&pid)?,
                    question_key: qk,
                    aspect_key: ak,
                    passport_label: lbl,
                    question_prompt: pr,
                    answer_text: ans,
                    updated_at: parse_dt(&up)?,
                });
            }
            out
        };

        // All analogues
        let analogues = {
            let mut stmt = self.conn.prepare(
                "SELECT id, project_id, name, take_good, reject_bad, my_edge, created_at, updated_at
                 FROM idea_analogues
                 ORDER BY project_id ASC, created_at ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                ))
            })?;
            let mut out = Vec::new();
            for r in rows {
                let (id, pid, name, take, rej, edge, cr, up) = r?;
                out.push(IdeaAnalogue {
                    id: parse_uuid(&id)?,
                    project_id: parse_uuid(&pid)?,
                    name,
                    take_good: take,
                    reject_bad: rej,
                    my_edge: edge,
                    created_at: parse_dt(&cr)?,
                    updated_at: parse_dt(&up)?,
                });
            }
            out
        };

        // All contour items (preserving bucket, analogue link, step link & completion state)
        let contour_items = {
            let mut stmt = self.conn.prepare(
                "SELECT c.id, c.project_id, c.turn_id, c.kind, c.bucket, c.text,
                        c.source_analogue_id, c.linked_step_id,
                        COALESCE(n.is_completed, 0), c.created_at
                 FROM idea_contour_items c
                 LEFT JOIN nodes n ON n.id = c.linked_step_id
                 ORDER BY c.project_id ASC, c.created_at ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, Option<String>>(6)?,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, i64>(8)?,
                    row.get::<_, String>(9)?,
                ))
            })?;
            let mut out = Vec::new();
            for r in rows {
                let (id, pid, tid, kind_s, bucket_s, text, src, linked, done_flag, cr) = r?;
                out.push(ContourItem {
                    id: parse_uuid(&id)?,
                    project_id: parse_uuid(&pid)?,
                    turn_id: tid.as_deref().map(parse_uuid).transpose()?,
                    kind: ContourKind::from_db(&kind_s)?,
                    bucket: ContourBucket::from_db(&bucket_s),
                    text,
                    source_analogue_id: src.as_deref().map(parse_uuid).transpose()?,
                    linked_step_id: linked.as_deref().map(parse_uuid).transpose()?,
                    linked_step_completed: done_flag != 0,
                    created_at: parse_dt(&cr)?,
                });
            }
            out
        };

        // All dilemmas
        let dilemmas = {
            let mut stmt = self.conn.prepare(
                "SELECT id, project_id, turn_id, question, options_json, status,
                        chosen_option_id, chosen_option, rationale, created_at, updated_at
                 FROM idea_dilemmas
                 ORDER BY project_id ASC, created_at ASC",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, String>(8)?,
                    row.get::<_, String>(9)?,
                    row.get::<_, String>(10)?,
                ))
            })?;
            let mut out = Vec::new();
            for r in rows {
                let (id, pid, tid, question, opts_json, status_s, cid, chosen, rationale, cr, up) =
                    r?;
                let options: Vec<DilemmaOption> =
                    serde_json::from_str(&opts_json).unwrap_or_default();
                out.push(IdeaDilemma {
                    id: parse_uuid(&id)?,
                    project_id: parse_uuid(&pid)?,
                    turn_id: tid.as_deref().map(parse_uuid).transpose()?,
                    question,
                    options,
                    status: DilemmaStatus::from_db(&status_s),
                    chosen_option_id: cid,
                    chosen_option: chosen,
                    rationale,
                    created_at: parse_dt(&cr)?,
                    updated_at: parse_dt(&up)?,
                });
            }
            out
        };

        let ideas_count = nodes
            .iter()
            .filter(|n| n.parent_id.is_none() && n.node_type == NodeType::Project)
            .count();
        let aspects_count = aspects.len();

        Ok(SpaceSnapshot {
            format: SNAPSHOT_FORMAT.to_string(),
            version: SNAPSHOT_VERSION,
            exported_at: Utc::now(),
            ideas_count,
            aspects_count,
            aspects,
            aspect_questions,
            nodes,
            project_aspects,
            turns,
            answers,
            analogues,
            contour_items,
            dilemmas,
        })
    }

    /// Serializes the complete workspace profile as pretty-printed UTF-8 JSON v2 (`&self`).
    pub fn export_json(&self) -> PmResult<String> {
        let snap = self.export_snapshot()?;
        serde_json::to_string_pretty(&snap)
            .map_err(|e| PmError::Validation(format!("Не вдалося серіалізувати JSON-знімок: {e}")))
    }

    /// Parses and atomically imports a JSON v2 snapshot with UUIDv7 deduplication and full FTS5 rebuild.
    pub fn import_json(&mut self, json_str: &str) -> PmResult<JsonImportReport> {
        let snapshot: SpaceSnapshot = serde_json::from_str(json_str).map_err(|e| {
            PmError::Validation(format!(
                "Некоректний файл JSON-бекапу «Ідея» (помилка розбору): {e}"
            ))
        })?;
        self.import_snapshot(&snapshot)
    }

    /// Atomically merges a validated `SpaceSnapshot` into the active profile without overwriting
    /// existing ideas (deduplicating by UUIDv7 / primary key) and rebuilds the FTS5 index.
    pub fn import_snapshot(&mut self, snapshot: &SpaceSnapshot) -> PmResult<JsonImportReport> {
        if snapshot.format != SNAPSHOT_FORMAT {
            return Err(PmError::Validation(format!(
                "Непідтримуваний формат файлу: очікувався «{SNAPSHOT_FORMAT}», отримано «{}»",
                snapshot.format
            )));
        }
        if snapshot.version != SNAPSHOT_VERSION {
            return Err(PmError::Validation(format!(
                "Непідтримувана версія знімка: v{} (підтримується v{SNAPSHOT_VERSION})",
                snapshot.version
            )));
        }

        self.clear_undo();
        let mut report = JsonImportReport::default();
        let now_str = Utc::now().to_rfc3339();
        let ordered_nodes = topo_sort_nodes(&snapshot.nodes);

        let tx = self.conn.unchecked_transaction()?;

        // 1. Upsert aspect definitions (preserves user edits & adds custom aspects cleanly)
        for a in &snapshot.aspects {
            tx.execute(
                "INSERT INTO aspect_definitions
                    (key, title, hint, anchor_example, color_hex, is_builtin, sort_order, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(key) DO UPDATE SET
                    title = excluded.title,
                    hint = excluded.hint,
                    anchor_example = excluded.anchor_example,
                    color_hex = excluded.color_hex,
                    sort_order = excluded.sort_order",
                params![
                    a.key,
                    a.title,
                    a.hint,
                    a.anchor_example,
                    a.color_hex,
                    i64::from(a.is_builtin),
                    a.sort_order,
                    now_str,
                ],
            )?;
            report.aspects_upserted += 1;
        }

        // 2. Upsert aspect questions safely across both `id` and `question_key` uniqueness
        for q in &snapshot.aspect_questions {
            let scope = if q.question_scope.trim().is_empty() {
                "idea"
            } else {
                q.question_scope.trim()
            };
            let updated = tx.execute(
                "UPDATE aspect_questions
                 SET aspect_key = ?1, passport_label = ?2, prompt = ?3,
                     placeholder = ?4, tier = ?5, sort_order = ?6,
                     topic_group = ?7, followup_prompt = ?8, min_words = ?9, question_scope = ?10
                 WHERE question_key = ?11",
                params![
                    q.aspect_key,
                    q.passport_label,
                    q.prompt,
                    q.placeholder,
                    i64::from(q.tier.clamp(1, 2)),
                    q.sort_order,
                    q.topic_group,
                    q.followup_prompt,
                    i64::from(q.min_words.clamp(1, 50)),
                    scope,
                    q.question_key,
                ],
            )?;
            if updated == 0 {
                tx.execute(
                    "INSERT OR IGNORE INTO aspect_questions
                        (id, aspect_key, question_key, passport_label, prompt, placeholder,
                         tier, sort_order, topic_group, followup_prompt, min_words, question_scope)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                    params![
                        q.id,
                        q.aspect_key,
                        q.question_key,
                        q.passport_label,
                        q.prompt,
                        q.placeholder,
                        i64::from(q.tier.clamp(1, 2)),
                        q.sort_order,
                        q.topic_group,
                        q.followup_prompt,
                        i64::from(q.min_words.clamp(1, 50)),
                        scope,
                    ],
                )?;
            }
            report.questions_upserted += 1;
        }

        // 3. Insert nodes in topological order with `turn_id = NULL` first so `idea_turns`
        //    (which reference `nodes.id`) can be inserted cleanly while keeping `PRAGMA foreign_keys = ON`.
        let mut pending_node_turn_links: Vec<(Uuid, Uuid)> = Vec::new();
        for n in ordered_nodes {
            let inserted = tx.execute(
                "INSERT OR IGNORE INTO nodes
                    (id, parent_id, node_type, title, short_description,
                     in_basket, is_completed, position_rank, turn_id, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7, NULL, ?8, ?9)",
                params![
                    n.id.to_string(),
                    n.parent_id.map(|u| u.to_string()),
                    n.node_type.as_str(),
                    n.title,
                    n.short_description,
                    i64::from(n.is_completed),
                    n.position_rank,
                    n.created_at.to_rfc3339(),
                    n.updated_at.to_rfc3339(),
                ],
            )?;
            let is_top_idea = n.parent_id.is_none() && n.node_type == NodeType::Project;
            if inserted > 0 {
                report.nodes_imported += 1;
                if is_top_idea {
                    report.ideas_imported += 1;
                }
                if let Some(tid) = n.turn_id {
                    pending_node_turn_links.push((n.id, tid));
                }
            } else if is_top_idea {
                report.ideas_skipped_existing += 1;
            }
        }

        // 4. Project aspects
        for link in &snapshot.project_aspects {
            tx.execute(
                "INSERT OR IGNORE INTO project_aspects (project_id, aspect_key, position, created_at)
                 VALUES (?1, ?2, ?3, ?4)",
                params![
                    link.project_id.to_string(),
                    link.aspect_key,
                    link.position,
                    link.created_at.to_rfc3339(),
                ],
            )?;
        }

        // 5. Evolution turns
        for t in &snapshot.turns {
            let n = tx.execute(
                "INSERT OR IGNORE INTO idea_turns
                    (id, project_id, turn_number, title, goal, status, summary,
                     alive_criteria, version_tag, resume_note, focus_step_id,
                     created_at, completed_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    t.id.to_string(),
                    t.project_id.to_string(),
                    i64::from(t.turn_number.max(1)),
                    t.title,
                    t.goal,
                    t.status.as_str(),
                    t.summary,
                    t.alive_criteria,
                    t.version_tag,
                    t.resume_note,
                    t.focus_step_id.map(|u| u.to_string()),
                    t.created_at.to_rfc3339(),
                    t.completed_at.map(|d| d.to_rfc3339()),
                ],
            )?;
            report.turns_imported += n;
        }

        // 5b. Attach `turn_id` to newly imported child nodes now that all `idea_turns` exist
        for (node_id, turn_id) in pending_node_turn_links {
            tx.execute(
                "UPDATE nodes SET turn_id = ?1 WHERE id = ?2",
                params![turn_id.to_string(), node_id.to_string()],
            )?;
        }

        // 6. Universal answers
        for ans in &snapshot.answers {
            let n = tx.execute(
                "INSERT OR IGNORE INTO idea_answers
                    (project_id, question_key, aspect_key, passport_label, question_prompt,
                     answer_text, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    ans.project_id.to_string(),
                    ans.question_key,
                    ans.aspect_key,
                    ans.passport_label,
                    ans.question_prompt,
                    ans.answer_text,
                    ans.updated_at.to_rfc3339(),
                ],
            )?;
            report.answers_imported += n;
        }

        // 7. Analogues (must precede contour_items due to source_analogue_id FK)
        for an in &snapshot.analogues {
            let n = tx.execute(
                "INSERT OR IGNORE INTO idea_analogues
                    (id, project_id, name, take_good, reject_bad, my_edge, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    an.id.to_string(),
                    an.project_id.to_string(),
                    an.name,
                    an.take_good,
                    an.reject_bad,
                    an.my_edge,
                    an.created_at.to_rfc3339(),
                    an.updated_at.to_rfc3339(),
                ],
            )?;
            report.analogues_imported += n;
        }

        // 8. Contour items
        for c in &snapshot.contour_items {
            let n = tx.execute(
                "INSERT OR IGNORE INTO idea_contour_items
                    (id, project_id, turn_id, kind, bucket, text,
                     source_analogue_id, linked_step_id, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    c.id.to_string(),
                    c.project_id.to_string(),
                    c.turn_id.map(|u| u.to_string()),
                    c.kind.as_str(),
                    c.bucket.as_str(),
                    c.text,
                    c.source_analogue_id.map(|u| u.to_string()),
                    c.linked_step_id.map(|u| u.to_string()),
                    c.created_at.to_rfc3339(),
                ],
            )?;
            report.contour_items_imported += n;
        }

        // 9. Dilemmas
        for d in &snapshot.dilemmas {
            let opts_json = serde_json::to_string(&d.options).unwrap_or_else(|_| "[]".into());
            let n = tx.execute(
                "INSERT OR IGNORE INTO idea_dilemmas
                    (id, project_id, turn_id, question, options_json, status,
                     chosen_option_id, chosen_option, rationale, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    d.id.to_string(),
                    d.project_id.to_string(),
                    d.turn_id.map(|u| u.to_string()),
                    d.question,
                    opts_json,
                    d.status.as_str(),
                    d.chosen_option_id,
                    d.chosen_option,
                    d.rationale,
                    d.created_at.to_rfc3339(),
                    d.updated_at.to_rfc3339(),
                ],
            )?;
            report.dilemmas_imported += n;
        }

        // 10. Rebuild FTS5 atomically so all imported Ukrainian text is immediately searchable!
        rebuild_search_index_tx(&tx)?;
        tx.commit()?;

        Ok(report)
    }

    /// Synthesizes a ready-to-code developer Starter Kit (`SPEC.md` + `TASKS.md`) from the
    /// Idea's live 6-block Passport (pure read-only `&self`).
    pub fn export_idea_starter_kit(&self, project_id: Uuid) -> PmResult<IdeaStarterKit> {
        let p = self.get_idea_passport(project_id)?;

        // --- SPEC.md (Blocks 1..4: Vision, Core, Scope, Non-Goals, Edge, Architectural Decisions) ---
        let mut spec = String::new();
        let ver_badge = if p.active_turn.version_tag.trim().is_empty() {
            String::new()
        } else {
            format!(" · `{}`", p.active_turn.version_tag.trim())
        };
        let aspects_line = if p.aspects.is_empty() {
            "Без аспекту".to_string()
        } else {
            p.aspects
                .iter()
                .map(|a| format!("`{}`", a.title))
                .collect::<Vec<_>>()
                .join(" · ")
        };

        writeln!(spec, "# SPEC — {}", p.project.title).ok();
        writeln!(
            spec,
            "{aspects_line} · **Виток {}: {}**{ver_badge}",
            p.active_turn.turn_number, p.active_turn.title
        )
        .ok();
        if !p.project.short_description.trim().is_empty() {
            writeln!(spec).ok();
            writeln!(spec, "> {}", p.project.short_description.trim()).ok();
        }
        writeln!(spec).ok();

        writeln!(spec, "## 1. Ядро та задум").ok();
        if p.core_anchors.is_empty() {
            writeln!(spec, "_Ядро ще формується._").ok();
        } else {
            for a in &p.core_anchors {
                writeln!(spec, "- **{}:** {}", a.passport_label, a.answer_text).ok();
            }
        }
        writeln!(spec).ok();

        writeln!(spec, "## 2. Контур можливостей").ok();
        let now_caps: Vec<_> = p
            .capabilities
            .iter()
            .filter(|c| c.bucket == ContourBucket::ActiveTurn)
            .collect();
        let future_caps: Vec<_> = p
            .capabilities
            .iter()
            .filter(|c| c.bucket == ContourBucket::Future)
            .collect();

        writeln!(spec, "### Беру в цей виток").ok();
        if now_caps.is_empty() {
            writeln!(spec, "_Поки не визначено._").ok();
        } else {
            for c in now_caps {
                let mark = if c.linked_step_completed { "x" } else { " " };
                writeln!(spec, "- [{mark}] {}", c.text).ok();
            }
        }
        writeln!(spec).ok();

        if !future_caps.is_empty() {
            writeln!(spec, "### На майбутнє (поза цим витком)").ok();
            for c in future_caps {
                writeln!(spec, "- {}", c.text).ok();
            }
            writeln!(spec).ok();
        }

        writeln!(spec, "### Принципово НЕ робить (Табу / Non-Goals)").ok();
        if p.taboos.is_empty() {
            writeln!(spec, "_Табу не зафіксовані._").ok();
        } else {
            for t in &p.taboos {
                writeln!(spec, "- {}", t.text).ok();
            }
        }
        writeln!(spec).ok();

        if !p.edges.is_empty() || !p.analogues.is_empty() {
            writeln!(spec, "### Відмінність і розбір аналогів").ok();
            for e in &p.edges {
                writeln!(spec, "- **Фішка:** {}", e.text).ok();
            }
            for an in &p.analogues {
                let mut chunks = Vec::new();
                if !an.take_good.is_empty() {
                    chunks.push(format!("беремо: {}", an.take_good));
                }
                if !an.reject_bad.is_empty() {
                    chunks.push(format!("відсікаємо: {}", an.reject_bad));
                }
                if !an.my_edge.is_empty() {
                    chunks.push(format!("інакше: {}", an.my_edge));
                }
                if !chunks.is_empty() {
                    writeln!(spec, "- **{}:** {}", an.name, chunks.join(" · ")).ok();
                }
            }
            writeln!(spec).ok();
        }

        writeln!(spec, "## 3. Архітектурні рішення та відкриті дилеми").ok();
        if p.resolved_dilemmas.is_empty() && p.open_dilemmas.is_empty() {
            writeln!(spec, "_Дилем поки не зафіксовано._").ok();
        } else {
            for d in &p.resolved_dilemmas {
                if d.rationale.is_empty() {
                    writeln!(spec, "- **{}** → **{}**", d.question, d.chosen_option).ok();
                } else {
                    writeln!(
                        spec,
                        "- **{}** → **{}** — {}",
                        d.question, d.chosen_option, d.rationale
                    )
                    .ok();
                }
            }
            for d in &p.open_dilemmas {
                writeln!(spec, "- **[Відкрита дилема]** {}", d.question).ok();
                for opt in &d.options {
                    writeln!(
                        spec,
                        "  - *{}* (+ {} / − {})",
                        opt.label,
                        if opt.pros.is_empty() { "—" } else { &opt.pros },
                        if opt.cost.is_empty() { "—" } else { &opt.cost },
                    )
                    .ok();
                }
            }
        }
        writeln!(spec).ok();

        writeln!(
            spec,
            "## 4. Критерій готовності Витку {} («Ожило!»)",
            p.active_turn.turn_number
        )
        .ok();
        if !p.active_turn.goal.trim().is_empty() {
            writeln!(spec, "- **Ціль:** {}", p.active_turn.goal.trim()).ok();
        }
        if !p.active_turn.alive_criteria.trim().is_empty() {
            writeln!(
                spec,
                "- **Як зрозумію, що ожило:** {}",
                p.active_turn.alive_criteria.trim()
            )
            .ok();
        }
        if p.active_turn.goal.trim().is_empty() && p.active_turn.alive_criteria.trim().is_empty() {
            writeln!(spec, "_Сформулюй 1 просте речення, після якого версія вважається живою._").ok();
        }

        // --- TASKS.md (Block 5 + 6: Focus, Breadcrumb, Hierarchical Tree, Deferred, Chronicle) ---
        let mut tasks = String::new();
        writeln!(
            tasks,
            "# TASKS — {} (Виток {}: {}){ver_badge}",
            p.project.title, p.active_turn.turn_number, p.active_turn.title
        )
        .ok();
        writeln!(tasks).ok();

        if !p.active_turn.resume_note.trim().is_empty() {
            writeln!(
                tasks,
                "> **На чому зупинились минулого разу:** {}",
                p.active_turn.resume_note.trim()
            )
            .ok();
            writeln!(tasks).ok();
        }

        if let Some(focus_id) = p.active_turn.focus_step_id
            && let Some(focus_step) = p
                .active_turn_steps
                .iter()
                .find(|s| s.id == focus_id && !s.is_completed)
        {
            writeln!(tasks, "## ★ Фокус на сьогодні").ok();
            writeln!(tasks, "- [ ] **{}**", focus_step.title).ok();
            writeln!(tasks).ok();
        }

        writeln!(
            tasks,
            "## Кроки витку ({}/{})",
            p.clarity.active_steps_done, p.clarity.active_steps_total
        )
        .ok();
        if p.active_turn_tree.is_empty() {
            writeln!(tasks, "_Кроки ще не розкладені._").ok();
        } else {
            for row in &p.active_turn_tree {
                let indent = "  ".repeat(row.depth);
                match row.node.node_type {
                    NodeType::Milestone => {
                        writeln!(
                            tasks,
                            "{indent}- **Ціль:** {} _({}/{})_",
                            row.node.title, row.progress.completed, row.progress.total
                        )
                        .ok();
                    }
                    NodeType::Step => {
                        let mark = if row.node.is_completed { "x" } else { " " };
                        writeln!(tasks, "{indent}- [{mark}] {}", row.node.title).ok();
                    }
                    NodeType::Project => {}
                }
            }
        }
        writeln!(tasks).ok();

        let future_list: Vec<_> = p
            .capabilities
            .iter()
            .filter(|c| c.bucket == ContourBucket::Future)
            .collect();
        if !future_list.is_empty() {
            writeln!(tasks, "## На майбутнє (не тисне зараз)").ok();
            for c in future_list {
                writeln!(tasks, "- {}", c.text).ok();
            }
            writeln!(tasks).ok();
        }

        if !p.completed_turns.is_empty() {
            writeln!(tasks, "## Літопис завершених витків").ok();
            for ch in &p.completed_turns {
                let ver = if ch.turn.version_tag.trim().is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", ch.turn.version_tag.trim())
                };
                let note = if ch.turn.summary.trim().is_empty() {
                    "Ожило".to_string()
                } else {
                    ch.turn.summary.trim().to_string()
                };
                writeln!(
                    tasks,
                    "- **Виток {}{ver} ({}):** {} _(кроків {}/{})_",
                    ch.turn.turn_number, ch.turn.title, note, ch.steps_done, ch.steps_total
                )
                .ok();
            }
        }

        Ok(IdeaStarterKit {
            spec_md: spec,
            tasks_md: tasks,
        })
    }

    /// Writes `SPEC.md` and `TASKS.md` for `project_id` directly into `dir` (pure read-only `&self`).
    pub fn write_idea_starter_kit_to_dir(
        &self,
        project_id: Uuid,
        dir: &Path,
    ) -> PmResult<(PathBuf, PathBuf)> {
        let kit = self.export_idea_starter_kit(project_id)?;
        std::fs::create_dir_all(dir)?;
        let spec_path = dir.join("SPEC.md");
        let tasks_path = dir.join("TASKS.md");
        std::fs::write(&spec_path, kit.spec_md)?;
        std::fs::write(&tasks_path, kit.tasks_md)?;
        Ok((spec_path, tasks_path))
    }
}

/// Ensures parent nodes always appear before their children regardless of JSON ordering.
fn topo_sort_nodes(nodes: &[Node]) -> Vec<&Node> {
    let by_id: HashMap<Uuid, &Node> = nodes.iter().map(|n| (n.id, n)).collect();
    let mut visited: HashSet<Uuid> = HashSet::with_capacity(nodes.len());
    let mut out: Vec<&Node> = Vec::with_capacity(nodes.len());

    fn visit<'a>(
        node: &'a Node,
        by_id: &HashMap<Uuid, &'a Node>,
        visited: &mut HashSet<Uuid>,
        out: &mut Vec<&'a Node>,
    ) {
        if !visited.insert(node.id) {
            return;
        }
        if let Some(pid) = node.parent_id
            && let Some(parent) = by_id.get(&pid)
        {
            visit(parent, by_id, visited, out);
        }
        out.push(node);
    }

    for n in nodes {
        visit(n, &by_id, &mut visited, &mut out);
    }
    out
}
