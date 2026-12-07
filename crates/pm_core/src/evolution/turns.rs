use std::collections::{HashMap, HashSet};

use chrono::Utc;
use rusqlite::params;
use uuid::Uuid;

use crate::error::{PmError, PmResult};
use crate::evolution::{DilemmaStatus, IdeaTurn, TurnReleasePreview, TurnStatus};
use crate::manager::search::{delete_doc, upsert_doc};
use crate::manager::{ProjectManager, parse_dt, parse_uuid, row_to_node};
use crate::models::{Node, NodeType, Progress, SearchDocKind, TreeRow};

impl ProjectManager {
    // --- Evolution Turns ("Витки еволюції") ---

    pub fn list_turns(&self, project_id: Uuid) -> PmResult<Vec<IdeaTurn>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, project_id, turn_number, title, goal, status, summary,
                    alive_criteria, version_tag, resume_note, focus_step_id,
                    created_at, completed_at
             FROM idea_turns
             WHERE project_id = ?1
             ORDER BY turn_number ASC",
        )?;
        let rows = stmt.query_map([project_id.to_string()], |row| {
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
        Ok(out)
    }

    /// Pure read-only lookup of the idea's active evolution turn.
    /// Never writes to SQLite (synthesizes an ephemeral Turn 1 only if a legacy DB lacks one).
    pub fn get_active_turn(&self, project_id: Uuid) -> PmResult<IdeaTurn> {
        let turns = self.list_turns(project_id)?;
        if let Some(active) = turns.iter().find(|t| t.status == TurnStatus::Active) {
            return Ok(active.clone());
        }
        let next_num = turns.iter().map(|t| t.turn_number).max().unwrap_or(0) + 1;
        let title = if next_num == 1 {
            "Основа".to_string()
        } else {
            format!("Еволюція {next_num}")
        };
        Ok(IdeaTurn {
            id: Uuid::nil(),
            project_id,
            turn_number: next_num,
            title,
            goal: String::new(),
            status: TurnStatus::Active,
            summary: String::new(),
            alive_criteria: String::new(),
            version_tag: String::new(),
            resume_note: String::new(),
            focus_step_id: None,
            created_at: Utc::now(),
            completed_at: None,
        })
    }

    /// Ensures the idea has a persisted active evolution turn (used only by write paths).
    pub fn ensure_active_turn(&mut self, project_id: Uuid) -> PmResult<IdeaTurn> {
        let turns = self.list_turns(project_id)?;
        if let Some(active) = turns.iter().find(|t| t.status == TurnStatus::Active) {
            return Ok(active.clone());
        }
        let next_num = turns.iter().map(|t| t.turn_number).max().unwrap_or(0) + 1;
        let title = if next_num == 1 {
            "Основа".to_string()
        } else {
            format!("Еволюція {next_num}")
        };
        let id = Uuid::now_v7();
        let now = Utc::now();
        self.conn.execute(
            "INSERT INTO idea_turns
                (id, project_id, turn_number, title, goal, status, summary,
                 alive_criteria, version_tag, resume_note, focus_step_id, created_at, completed_at)
             VALUES (?1, ?2, ?3, ?4, '', 'active', '', '', '', '', NULL, ?5, NULL)",
            params![
                id.to_string(),
                project_id.to_string(),
                i64::from(next_num),
                title,
                now.to_rfc3339(),
            ],
        )?;
        Ok(IdeaTurn {
            id,
            project_id,
            turn_number: next_num,
            title,
            goal: String::new(),
            status: TurnStatus::Active,
            summary: String::new(),
            alive_criteria: String::new(),
            version_tag: String::new(),
            resume_note: String::new(),
            focus_step_id: None,
            created_at: now,
            completed_at: None,
        })
    }

    pub fn update_turn_details(
        &mut self,
        turn_id: Uuid,
        title: &str,
        goal: &str,
    ) -> PmResult<IdeaTurn> {
        let title = title.trim();
        if title.is_empty() {
            return Err(PmError::Validation("Назва витку не може бути порожньою".into()));
        }
        self.conn.execute(
            "UPDATE idea_turns SET title = ?1, goal = ?2 WHERE id = ?3",
            params![title, goal.trim(), turn_id.to_string()],
        )?;
        let project_id: String = self.conn.query_row(
            "SELECT project_id FROM idea_turns WHERE id = ?1",
            [turn_id.to_string()],
            |row| row.get(0),
        )?;
        let pid = parse_uuid(&project_id)?;
        self.reindex_project_evolution_fts(pid)?;
        self.list_turns(pid)?
            .into_iter()
            .find(|t| t.id == turn_id)
            .ok_or_else(|| PmError::Validation("Виток не знайдено".into()))
    }

    /// Saves the warm «На чому я зупинився?» breadcrumb note for instant return after a break.
    pub fn update_turn_resume_note(&mut self, turn_id: Uuid, resume_note: &str) -> PmResult<()> {
        self.conn.execute(
            "UPDATE idea_turns SET resume_note = ?1 WHERE id = ?2",
            params![resume_note.trim(), turn_id.to_string()],
        )?;
        if let Ok(pid_s) = self.conn.query_row(
            "SELECT project_id FROM idea_turns WHERE id = ?1",
            [turn_id.to_string()],
            |r| r.get::<_, String>(0),
        ) {
            self.reindex_project_evolution_fts(parse_uuid(&pid_s)?)?;
        }
        Ok(())
    }

    /// Saves the turn's human release marker («Як зрозумію, що воно ожило?» + optional version tag).
    pub fn update_turn_alive_meta(
        &mut self,
        turn_id: Uuid,
        alive_criteria: &str,
        version_tag: &str,
    ) -> PmResult<()> {
        self.conn.execute(
            "UPDATE idea_turns SET alive_criteria = ?1, version_tag = ?2 WHERE id = ?3",
            params![alive_criteria.trim(), version_tag.trim(), turn_id.to_string()],
        )?;
        if let Ok(pid_s) = self.conn.query_row(
            "SELECT project_id FROM idea_turns WHERE id = ?1",
            [turn_id.to_string()],
            |r| r.get::<_, String>(0),
        ) {
            self.reindex_project_evolution_fts(parse_uuid(&pid_s)?)?;
        }
        Ok(())
    }

    /// Highlights one single step as «Фокус на сьогодні» to eliminate solo-creator overwhelm.
    pub fn set_turn_focus_step(&mut self, turn_id: Uuid, step_id: Option<Uuid>) -> PmResult<()> {
        self.conn.execute(
            "UPDATE idea_turns SET focus_step_id = ?1 WHERE id = ?2",
            params![step_id.map(|u| u.to_string()), turn_id.to_string()],
        )?;
        Ok(())
    }

    /// Gently summarizes what is done vs still open before marking a Turn as «Ожило!».
    /// Pure read-only (`&self`).
    pub fn inspect_turn_release(&self, project_id: Uuid) -> PmResult<TurnReleasePreview> {
        let active = self.get_active_turn(project_id)?;
        let tree = self.list_turn_tree(project_id, &active)?;
        let completed_steps = tree
            .iter()
            .filter(|r| r.node.node_type == NodeType::Step && r.node.is_completed)
            .count();
        let unfinished_steps = tree
            .iter()
            .filter(|r| r.node.node_type == NodeType::Step && !r.node.is_completed)
            .count();
        let open_dilemmas = self
            .list_dilemmas(project_id)?
            .into_iter()
            .filter(|d| d.status == DilemmaStatus::Open)
            .count();
        Ok(TurnReleasePreview {
            turn_number: active.turn_number,
            completed_steps,
            unfinished_steps,
            open_dilemmas,
        })
    }

    /// Marks the active turn as «Ожило!» (with optional version tag & summary) and opens Turn N+1.
    /// When `carry_over_unfinished` is true, incomplete steps (and their parent Milestones),
    /// open dilemmas, and uncompleted `ActiveTurn` capabilities flow cleanly into Turn N+1!
    pub fn release_turn_and_start_next(
        &mut self,
        project_id: Uuid,
        version_tag: &str,
        completion_summary: &str,
        carry_over_unfinished: bool,
        next_turn_title: &str,
        next_turn_goal: &str,
    ) -> PmResult<IdeaTurn> {
        let active = self.ensure_active_turn(project_id)?;
        let now = Utc::now();
        let now_str = now.to_rfc3339();
        let next_num = active.turn_number + 1;
        let next_title = if next_turn_title.trim().is_empty() {
            format!("Еволюція {next_num}")
        } else {
            next_turn_title.trim().to_string()
        };
        let next_id = Uuid::now_v7();
        let active_id_s = active.id.to_string();
        let next_id_s = next_id.to_string();
        let pid_s = project_id.to_string();

        // Collect all nodes belonging to this turn before opening Turn N+1
        let turn_tree = self.list_turn_tree(project_id, &active)?;

        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "UPDATE idea_turns
             SET status = 'completed', summary = ?1, version_tag = ?2, completed_at = ?3
             WHERE id = ?4",
            params![
                completion_summary.trim(),
                version_tag.trim(),
                now_str,
                active_id_s
            ],
        )?;
        // First tag all untagged turn-1 descendants so completed ones stay attached to Turn 1
        if active.turn_number == 1 {
            for row in &turn_tree {
                if row.node.turn_id.is_none() {
                    tx.execute(
                        "UPDATE nodes SET turn_id = ?1 WHERE id = ?2",
                        params![active_id_s, row.node.id.to_string()],
                    )?;
                }
            }
        }
        tx.execute(
            "INSERT INTO idea_turns
                (id, project_id, turn_number, title, goal, status, summary,
                 alive_criteria, version_tag, resume_note, focus_step_id, created_at, completed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 'active', '', '', '', '', NULL, ?6, NULL)",
            params![
                next_id_s,
                pid_s,
                i64::from(next_num),
                next_title,
                next_turn_goal.trim(),
                now_str,
            ],
        )?;

        if carry_over_unfinished {
            // 1. Carry incomplete steps into Turn N+1
            let mut carried_parents: HashSet<Uuid> = HashSet::new();
            for row in &turn_tree {
                if row.node.node_type == NodeType::Step && !row.node.is_completed {
                    tx.execute(
                        "UPDATE nodes SET turn_id = ?1 WHERE id = ?2",
                        params![next_id_s, row.node.id.to_string()],
                    )?;
                    if let Some(par) = row.node.parent_id
                        && par != project_id
                    {
                        carried_parents.insert(par);
                    }
                }
            }
            // 2. Carry parent Milestones that still contain incomplete steps (or have 0 steps yet)
            for row in &turn_tree {
                if row.node.node_type == NodeType::Milestone
                    && (carried_parents.contains(&row.node.id)
                        || row.progress.total == 0
                        || row.progress.completed < row.progress.total)
                {
                    tx.execute(
                        "UPDATE nodes SET turn_id = ?1 WHERE id = ?2",
                        params![next_id_s, row.node.id.to_string()],
                    )?;
                }
            }
            // 3. Carry open dilemmas into Turn N+1
            tx.execute(
                "UPDATE idea_dilemmas SET turn_id = ?1 WHERE project_id = ?2 AND status = 'open'",
                params![next_id_s, pid_s],
            )?;
            // 4. Carry uncompleted ActiveTurn capabilities into Turn N+1
            tx.execute(
                "UPDATE idea_contour_items
                 SET turn_id = ?1
                 WHERE project_id = ?2
                   AND kind = 'capability'
                   AND bucket = 'active_turn'
                   AND (linked_step_id IS NULL
                        OR linked_step_id IN (SELECT id FROM nodes WHERE is_completed = 0))",
                params![next_id_s, pid_s],
            )?;
        }

        tx.commit()?;
        self.reindex_project_evolution_fts(project_id)?;

        Ok(IdeaTurn {
            id: next_id,
            project_id,
            turn_number: next_num,
            title: next_title,
            goal: next_turn_goal.trim().to_string(),
            status: TurnStatus::Active,
            summary: String::new(),
            alive_criteria: String::new(),
            version_tag: String::new(),
            resume_note: String::new(),
            focus_step_id: None,
            created_at: now,
            completed_at: None,
        })
    }

    /// Backwards-compatible helper that marks the active turn completed with carry-over enabled.
    pub fn complete_turn_and_start_next(
        &mut self,
        project_id: Uuid,
        completion_summary: &str,
        next_turn_title: &str,
        next_turn_goal: &str,
    ) -> PmResult<IdeaTurn> {
        self.release_turn_and_start_next(
            project_id,
            "",
            completion_summary,
            true,
            next_turn_title,
            next_turn_goal,
        )
    }

    /// Creates a concrete Step inside the project's active evolution turn.
    pub fn create_turn_step(&mut self, project_id: Uuid, title: &str) -> PmResult<Node> {
        let active = self.ensure_active_turn(project_id)?;
        let node = self.create_child_node(project_id, NodeType::Step, title, "")?;
        self.conn.execute(
            "UPDATE nodes SET turn_id = ?1 WHERE id = ?2",
            params![active.id.to_string(), node.id.to_string()],
        )?;
        self.get_node(node.id)
    }

    /// Creates a Goal (`Milestone`) inside the project's active evolution turn.
    pub fn create_turn_milestone(&mut self, project_id: Uuid, title: &str) -> PmResult<Node> {
        let active = self.ensure_active_turn(project_id)?;
        let node = self.create_child_node(project_id, NodeType::Milestone, title, "")?;
        self.conn.execute(
            "UPDATE nodes SET turn_id = ?1 WHERE id = ?2",
            params![active.id.to_string(), node.id.to_string()],
        )?;
        self.get_node(node.id)
    }

    /// Creates a nested Step under an existing Goal (`Milestone`), inheriting its `turn_id`.
    pub fn create_step_under_milestone(&mut self, milestone_id: Uuid, title: &str) -> PmResult<Node> {
        let ms = self.get_node(milestone_id)?;
        if ms.node_type != NodeType::Milestone {
            return Err(PmError::Validation(
                "Додавати підкроки можна лише всередину Цілі".into(),
            ));
        }
        let step = self.create_child_node(milestone_id, NodeType::Step, title, "")?;
        if let Some(tid) = ms.turn_id {
            self.conn.execute(
                "UPDATE nodes SET turn_id = ?1 WHERE id = ?2",
                params![tid.to_string(), step.id.to_string()],
            )?;
        }
        self.get_node(step.id)
    }

    /// Solo-companion «Я застряг → Розбити страшний крок» helper:
    /// converts an intimidating `Step` into a Goal (`Milestone`) containing tiny 15-min micro-steps.
    pub fn split_step_into_micro_steps(
        &mut self,
        step_id: Uuid,
        micro_titles: &[String],
    ) -> PmResult<Vec<Node>> {
        let step = self.get_node(step_id)?;
        if step.node_type != NodeType::Step {
            return Err(PmError::Validation("Розбити можна лише крок".into()));
        }
        let cleaned: Vec<String> = micro_titles
            .iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if cleaned.is_empty() {
            return Err(PmError::Validation(
                "Вкажи хоча б одну маленьку дію на 15 хвилин".into(),
            ));
        }

        let parent_id = step
            .parent_id
            .ok_or_else(|| PmError::Validation("У кроку відсутній батьківський вузол".into()))?;
        let root_project = self.find_owning_project_id(parent_id)?;
        let now_str = Utc::now().to_rfc3339();
        let ms_id = Uuid::now_v7();
        let turn_str = step.turn_id.map(|u| u.to_string());

        let tx = self.conn.unchecked_transaction()?;
        // Replace the daunting Step with a Goal of the same name at the exact same rank!
        tx.execute(
            "INSERT INTO nodes (id, parent_id, node_type, title, short_description,
                                in_basket, is_completed, position_rank, turn_id, created_at, updated_at)
             VALUES (?1, ?2, 'milestone', ?3, ?4, 0, 0, ?5, ?6, ?7, ?7)",
            params![
                ms_id.to_string(),
                parent_id.to_string(),
                step.title,
                step.short_description,
                step.position_rank,
                turn_str,
                now_str,
            ],
        )?;

        let mut created_ids = Vec::with_capacity(cleaned.len());
        for (idx, m_title) in cleaned.iter().enumerate() {
            let sid = Uuid::now_v7();
            let rank = ((idx + 1) as f64) * 1024.0;
            tx.execute(
                "INSERT INTO nodes (id, parent_id, node_type, title, short_description,
                                    in_basket, is_completed, position_rank, turn_id, created_at, updated_at)
                 VALUES (?1, ?2, 'step', ?3, '', 0, 0, ?4, ?5, ?6, ?6)",
                params![
                    sid.to_string(),
                    ms_id.to_string(),
                    m_title,
                    rank,
                    turn_str,
                    now_str,
                ],
            )?;
            created_ids.push(sid);
        }

        // Point any focus_step_id on this daunting step to the very first micro-step!
        if let Some(first_micro) = created_ids.first() {
            tx.execute(
                "UPDATE idea_turns SET focus_step_id = ?1 WHERE focus_step_id = ?2",
                params![first_micro.to_string(), step_id.to_string()],
            )?;
        }
        // Relink any contour item that pointed to the big step to the first micro-step
        if let Some(first_micro) = created_ids.first() {
            tx.execute(
                "UPDATE idea_contour_items SET linked_step_id = ?1 WHERE linked_step_id = ?2",
                params![first_micro.to_string(), step_id.to_string()],
            )?;
        }

        tx.execute("DELETE FROM nodes WHERE id = ?1", [step_id.to_string()])?;
        delete_doc(&tx, step_id, SearchDocKind::Node)?;
        upsert_doc(
            &tx,
            ms_id,
            SearchDocKind::Node,
            root_project,
            &step.title,
            &step.short_description,
        )?;
        for (sid, m_title) in created_ids.iter().zip(cleaned.iter()) {
            upsert_doc(
                &tx,
                *sid,
                SearchDocKind::Node,
                root_project,
                m_title,
                "",
            )?;
        }
        tx.commit()?;

        let mut out = Vec::with_capacity(created_ids.len());
        for id in created_ids {
            out.push(self.get_node(id)?);
        }
        Ok(out)
    }

    /// Lists the full hierarchical tree (Goals + nested Steps) belonging to a specific turn.
    pub fn list_turn_tree(&self, project_id: Uuid, turn: &IdeaTurn) -> PmResult<Vec<TreeRow>> {
        let mut stmt = self.conn.prepare(
            "WITH RECURSIVE sub(id) AS (
                SELECT id FROM nodes WHERE parent_id = ?1
                UNION ALL
                SELECT n.id FROM nodes n JOIN sub s ON n.parent_id = s.id
             )
             SELECT n.id, n.parent_id, n.node_type, n.title, n.short_description,
                    n.is_completed, n.position_rank, n.turn_id, n.created_at, n.updated_at
             FROM nodes n
             JOIN sub s ON n.id = s.id
             WHERE n.node_type IN ('milestone', 'step')
               AND (n.turn_id = ?2 OR (?3 = 1 AND n.turn_id IS NULL))
             ORDER BY n.position_rank ASC, n.created_at ASC, n.id ASC",
        )?;
        let nodes: Vec<Node> = stmt
            .query_map(
                params![
                    project_id.to_string(),
                    turn.id.to_string(),
                    i64::from(turn.turn_number == 1),
                ],
                row_to_node,
            )?
            .collect::<Result<Vec<_>, _>>()?;

        let visible_ids: HashSet<Uuid> = nodes.iter().map(|n| n.id).collect();
        let mut by_parent: HashMap<Uuid, Vec<Node>> = HashMap::new();
        for n in nodes {
            // If a step was carried over while its parent milestone stayed in an older turn,
            // surface the step cleanly at the top level of the current turn!
            let effective_parent = match n.parent_id {
                Some(pid) if pid == project_id || visible_ids.contains(&pid) => pid,
                _ => project_id,
            };
            by_parent.entry(effective_parent).or_default().push(n);
        }

        fn subtree_progress(id: Uuid, by_parent: &HashMap<Uuid, Vec<Node>>) -> Progress {
            let mut done = 0u32;
            let mut total = 0u32;
            if let Some(children) = by_parent.get(&id) {
                for ch in children {
                    if ch.node_type == NodeType::Step {
                        total += 1;
                        if ch.is_completed {
                            done += 1;
                        }
                    } else {
                        let sub = subtree_progress(ch.id, by_parent);
                        done += sub.completed;
                        total += sub.total;
                    }
                }
            }
            Progress {
                completed: done,
                total,
            }
        }

        fn walk(
            parent_id: Uuid,
            depth: usize,
            by_parent: &HashMap<Uuid, Vec<Node>>,
            out: &mut Vec<TreeRow>,
        ) {
            if let Some(children) = by_parent.get(&parent_id) {
                for ch in children {
                    let progress = if ch.node_type == NodeType::Step {
                        Progress {
                            completed: u32::from(ch.is_completed),
                            total: 1,
                        }
                    } else {
                        subtree_progress(ch.id, by_parent)
                    };
                    let child_count = by_parent.get(&ch.id).map_or(0, Vec::len);
                    out.push(TreeRow {
                        node: ch.clone(),
                        depth,
                        progress,
                        child_count,
                    });
                    walk(ch.id, depth + 1, by_parent, out);
                }
            }
        }

        let mut rows = Vec::new();
        walk(project_id, 0, &by_parent, &mut rows);
        Ok(rows)
    }

    /// Lists all flat `Step` nodes belonging to a specific turn (including steps under Milestones).
    pub fn list_turn_steps(&self, project_id: Uuid, turn: &IdeaTurn) -> PmResult<Vec<Node>> {
        Ok(self
            .list_turn_tree(project_id, turn)?
            .into_iter()
            .filter(|r| r.node.node_type == NodeType::Step)
            .map(|r| r.node)
            .collect())
    }

}
