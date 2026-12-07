use std::fmt::Write as _;

use chrono::Utc;
use rusqlite::params;
use uuid::Uuid;

use crate::error::{PmError, PmResult};
use crate::manager::nodes::insert_initial_turn;
use crate::manager::search::rebuild_search_index_tx;
use crate::manager::ProjectManager;
use crate::models::MarkdownImportReport;
use crate::ranking;

impl ProjectManager {
    /// Exports all top-level ideas in the active profile as clean, human-readable Markdown
    /// using the canonical 6-block Idea Passport format. Pure read-only (`&self`).
    pub fn export_markdown(&self) -> PmResult<String> {
        let mut out = String::new();
        writeln!(out, "# Простір ідей").ok();
        writeln!(out).ok();

        let ideas = self.list_top_level_ideas()?;
        if ideas.is_empty() {
            writeln!(out, "_Простір ідей поки порожній._").ok();
            writeln!(out).ok();
            return Ok(out);
        }

        for (idx, idea) in ideas.iter().enumerate() {
            if idx > 0 {
                writeln!(out, "---").ok();
                writeln!(out).ok();
            }
            let md = self.export_idea_passport_markdown(idea.id)?;
            // Demote H1 (`# Title`) to H2 (`## Ідея: Title`) so multiple ideas fit cleanly in one file.
            for (line_idx, line) in md.lines().enumerate() {
                if line_idx == 0 && let Some(title) = line.strip_prefix("# ") {
                    writeln!(out, "## Ідея: {title}").ok();
                } else if let Some(h2) = line.strip_prefix("## ") {
                    writeln!(out, "### {h2}").ok();
                } else if let Some(h3) = line.strip_prefix("### ") {
                    writeln!(out, "#### {h3}").ok();
                } else {
                    writeln!(out, "{line}").ok();
                }
            }
        }

        Ok(out)
    }

    /// Imports ideas, milestones, checklist steps, and core notes from Markdown into the
    /// canonical v4 model (inside one atomic transaction).
    pub fn import_markdown(&mut self, content: &str) -> PmResult<MarkdownImportReport> {
        self.clear_undo();
        let mut report = MarkdownImportReport::default();

        let tx = self.conn.unchecked_transaction()?;
        let now_str = Utc::now().to_rfc3339();

        // Active idea: (project_id, turn1_id)
        let mut current_project: Option<(Uuid, Uuid)> = None;
        let mut milestone_stack: Vec<(usize, Uuid)> = Vec::new();

        for (zero_idx, raw_line) in content.lines().enumerate() {
            let line_no = zero_idx + 1;
            let trimmed = raw_line.trim();
            if trimmed.is_empty() || trimmed == "---" {
                continue;
            }

            // Skip top-level document H1
            if trimmed.starts_with("# ") {
                continue;
            }

            // Idea heading (`## Ідея: ...`, `## Проєкт: ...`, or plain `## Title`)
            if let Some(rest) = trimmed.strip_prefix("## ") {
                let rest = rest.trim();
                let title = rest
                    .strip_prefix("Ідея:")
                    .or_else(|| rest.strip_prefix("Проєкт:"))
                    .or_else(|| rest.strip_prefix("Підпроєкт:"))
                    .map(str::trim)
                    .unwrap_or(rest)
                    .trim_end_matches("[Грандіозний]")
                    .trim();

                if title.is_empty() {
                    return Err(PmError::MarkdownParse {
                        line: line_no,
                        message: "Порожня назва ідеї у заголовку".into(),
                    });
                }

                milestone_stack.clear();
                let new_id = Uuid::now_v7();
                let rank = ranking::next_append_rank(&tx, None, false)?;

                tx.execute(
                    "INSERT INTO nodes (id, parent_id, node_type, title, short_description,
                                        in_basket, is_completed, position_rank, turn_id, created_at, updated_at)
                     VALUES (?1, NULL, 'project', ?2, '', 0, 0, ?3, NULL, ?4, ?4)",
                    params![new_id.to_string(), title, rank, now_str],
                )?;
                let turn1_id = insert_initial_turn(&tx, new_id, &now_str)?;

                current_project = Some((new_id, turn1_id));
                report.projects_created += 1;
                continue;
            }

            // Ignore structural sub-headings (`### ...`, `#### ...`)
            if trimmed.starts_with("###") {
                continue;
            }

            let Some((project_id, turn_id)) = current_project else {
                continue;
            };

            let indent = raw_line.chars().take_while(|&c| c == ' ').count();

            // Checklist step: `- [x] ...` or `- [ ] ...`
            if let Some(rest) = trimmed
                .strip_prefix("- [x] ")
                .or_else(|| trimmed.strip_prefix("- [X] "))
                .or_else(|| trimmed.strip_prefix("- [ ] "))
            {
                let is_completed = trimmed.starts_with("- [x]") || trimmed.starts_with("- [X]");
                let step_title = rest.trim();
                if step_title.is_empty() {
                    continue;
                }

                while let Some(&(m_indent, _)) = milestone_stack.last() {
                    if m_indent >= indent {
                        milestone_stack.pop();
                    } else {
                        break;
                    }
                }
                let parent_id = milestone_stack
                    .last()
                    .map(|&(_, id)| id)
                    .unwrap_or(project_id);
                let step_id = Uuid::now_v7();
                let rank = ranking::next_append_rank(&tx, Some(parent_id), false)?;

                tx.execute(
                    "INSERT INTO nodes (id, parent_id, node_type, title, short_description,
                                        in_basket, is_completed, position_rank, turn_id, created_at, updated_at)
                     VALUES (?1, ?2, 'step', ?3, '', 0, ?4, ?5, ?6, ?7, ?7)",
                    params![
                        step_id.to_string(),
                        parent_id.to_string(),
                        step_title,
                        i64::from(is_completed),
                        rank,
                        turn_id.to_string(),
                        now_str,
                    ],
                )?;
                report.steps_created += 1;
                continue;
            }

            // Milestone line: `- **Ціль:** Назва`
            if let Some(m_rest) = trimmed.strip_prefix("- **Ціль:**") {
                let m_title = m_rest.trim();
                if m_title.is_empty() {
                    continue;
                }

                while let Some(&(m_indent, _)) = milestone_stack.last() {
                    if m_indent >= indent {
                        milestone_stack.pop();
                    } else {
                        break;
                    }
                }
                let parent_id = milestone_stack
                    .last()
                    .map(|&(_, id)| id)
                    .unwrap_or(project_id);
                let m_id = Uuid::now_v7();
                let rank = ranking::next_append_rank(&tx, Some(parent_id), false)?;

                tx.execute(
                    "INSERT INTO nodes (id, parent_id, node_type, title, short_description,
                                        in_basket, is_completed, position_rank, turn_id, created_at, updated_at)
                     VALUES (?1, ?2, 'milestone', ?3, '', 0, 0, ?4, ?5, ?6, ?6)",
                    params![
                        m_id.to_string(),
                        parent_id.to_string(),
                        m_title,
                        rank,
                        turn_id.to_string(),
                        now_str,
                    ],
                )?;
                milestone_stack.push((indent, m_id));
                report.milestones_created += 1;
                continue;
            }

            // Key-value core anchor lines: `- **Ключ:** Значення` -> `idea_answers`
            if let Some(meta) = trimmed.strip_prefix("- **")
                && let Some((key, val)) = meta.split_once(":**")
            {
                let label = key.trim();
                let value = val.trim().replace("\\n", "\n");
                if value.is_empty()
                    || matches!(label, "Стан" | "Серверний шар" | "Прогрес")
                {
                    continue;
                }
                if label == "Опис" {
                    tx.execute(
                        "UPDATE nodes SET short_description = ?1 WHERE id = ?2",
                        params![value, project_id.to_string()],
                    )?;
                } else {
                    let q_key = format!("imported.{}", Uuid::now_v7().simple());
                    tx.execute(
                        "INSERT OR IGNORE INTO idea_answers
                            (project_id, question_key, aspect_key, passport_label, question_prompt, answer_text, updated_at)
                         VALUES (?1, ?2, 'imported', ?3, ?3, ?4, ?5)",
                        params![project_id.to_string(), q_key, label, value, now_str],
                    )?;
                }
            }
        }

        rebuild_search_index_tx(&tx)?;
        tx.commit()?;
        Ok(report)
    }
}
