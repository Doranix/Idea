use std::collections::HashMap;

use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, params};
use uuid::Uuid;

use crate::error::{PmError, PmResult};
use crate::manager::search::{delete_doc, rebuild_search_index_tx, upsert_doc};
use crate::manager::{NODE_SELECT_COLS, ProjectManager, parse_uuid, row_to_node};
use crate::models::{
    DeleteImpact, DeleteStrategy, DeletedStepUndo, InsertPosition, Node, NodeType, Progress,
    SearchDocKind, TreeRow,
};
use crate::ranking;

impl ProjectManager {
    /// Captures a new Idea into the unified Space and initializes `Виток 1: Основа` atomically.
    pub fn create_idea(&mut self, title: &str, short_description: &str) -> PmResult<Node> {
        let title = title.trim();
        if title.is_empty() {
            return Err(PmError::Validation(
                "Назва ідеї не може бути порожньою".into(),
            ));
        }
        self.clear_undo();

        let id = Uuid::now_v7();
        let now_str = Utc::now().to_rfc3339();
        let tx = self.conn.unchecked_transaction()?;
        let rank = ranking::next_append_rank(&tx, None, false)?;

        tx.execute(
            "INSERT INTO nodes (id, parent_id, node_type, title, short_description,
                                in_basket, is_completed, position_rank, turn_id, created_at, updated_at)
             VALUES (?1, NULL, 'project', ?2, ?3, 0, 0, ?4, NULL, ?5, ?5)",
            params![id.to_string(), title, short_description.trim(), rank, now_str],
        )?;

        insert_initial_turn(&tx, id, &now_str)?;
        upsert_doc(
            &tx,
            id,
            SearchDocKind::Node,
            Some(id),
            title,
            short_description.trim(),
        )?;
        tx.commit()?;

        self.get_node(id)
    }

    /// Creates a top-level Idea (`parent_id = None`) or a nested subproject under `parent_id`.
    pub fn create_project(
        &mut self,
        parent_id: Option<Uuid>,
        title: &str,
        short_description: &str,
    ) -> PmResult<Node> {
        match parent_id {
            Some(pid) => self.create_child_node(pid, NodeType::Project, title, short_description),
            None => self.create_idea(title, short_description),
        }
    }

    /// Creates a child node (`Project`, `Milestone`, or `Step`) inside an existing parent node.
    pub fn create_child_node(
        &mut self,
        parent_id: Uuid,
        node_type: NodeType,
        title: &str,
        short_description: &str,
    ) -> PmResult<Node> {
        let title = title.trim();
        if title.is_empty() {
            return Err(PmError::Validation(
                "Назва вузла не може бути порожньою".into(),
            ));
        }

        let parent = self.get_node(parent_id)?;
        if !NodeType::can_have_child(Some(parent.node_type), node_type) {
            return Err(PmError::InvalidHierarchy {
                parent: Some(parent.node_type),
                child: node_type,
            });
        }
        self.clear_undo();

        let id = Uuid::now_v7();
        let now_str = Utc::now().to_rfc3339();
        let owner_project = if node_type == NodeType::Project {
            Some(id)
        } else {
            self.find_owning_project_id(parent_id)?
        };

        // Inherit parent's `turn_id` automatically when adding steps inside a Milestone.
        let inherited_turn = parent.turn_id;

        let tx = self.conn.unchecked_transaction()?;
        let rank = ranking::next_append_rank(&tx, Some(parent_id), false)?;

        tx.execute(
            "INSERT INTO nodes (id, parent_id, node_type, title, short_description,
                                in_basket, is_completed, position_rank, turn_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, 0, ?6, ?7, ?8, ?8)",
            params![
                id.to_string(),
                parent_id.to_string(),
                node_type.as_str(),
                title,
                short_description.trim(),
                rank,
                inherited_turn.map(|u| u.to_string()),
                now_str
            ],
        )?;

        if node_type == NodeType::Project {
            insert_initial_turn(&tx, id, &now_str)?;
        }

        upsert_doc(
            &tx,
            id,
            SearchDocKind::Node,
            owner_project,
            title,
            short_description.trim(),
        )?;
        tx.commit()?;

        self.get_node(id)
    }

    pub fn get_node(&self, node_id: Uuid) -> PmResult<Node> {
        let sql = format!("SELECT {NODE_SELECT_COLS} FROM nodes WHERE id = ?1");
        self.conn
            .query_row(&sql, [node_id.to_string()], row_to_node)
            .optional()?
            .ok_or(PmError::NotFound {
                kind: "вузол",
                id: node_id,
            })
    }

    /// Lists all top-level ideas ordered by `position_rank ASC`.
    pub fn list_top_level_ideas(&self) -> PmResult<Vec<Node>> {
        let sql = format!(
            "SELECT {NODE_SELECT_COLS}
             FROM nodes
             WHERE parent_id IS NULL AND node_type = 'project'
             ORDER BY position_rank ASC, created_at ASC, id ASC"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt
            .query_map([], row_to_node)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn update_node_basic(
        &mut self,
        node_id: Uuid,
        title: &str,
        short_description: &str,
    ) -> PmResult<Node> {
        let title = title.trim();
        if title.is_empty() {
            return Err(PmError::Validation("Назва не може бути порожньою".into()));
        }
        let existing = self.get_node(node_id)?;
        let owner_project = if existing.node_type == NodeType::Project {
            Some(node_id)
        } else {
            self.find_owning_project_id(node_id)?
        };
        self.clear_undo();

        let now_str = Utc::now().to_rfc3339();
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "UPDATE nodes SET title = ?1, short_description = ?2, updated_at = ?3 WHERE id = ?4",
            params![title, short_description.trim(), now_str, node_id.to_string()],
        )?;
        upsert_doc(
            &tx,
            node_id,
            SearchDocKind::Node,
            owner_project,
            title,
            short_description.trim(),
        )?;
        if existing.node_type == NodeType::Project {
            let evo_body =
                crate::manager::search::collect_evolution_search_body(&tx, &node_id.to_string())?;
            if !evo_body.is_empty() {
                upsert_doc(
                    &tx,
                    node_id,
                    SearchDocKind::IdeaEvolution,
                    Some(node_id),
                    title,
                    &evo_body,
                )?;
            }
        }
        tx.commit()?;

        self.get_node(node_id)
    }

    /// Toggles binary completion for a `Step` node (forbidden on `Project` / `Milestone`).
    pub fn toggle_step_completed(&mut self, step_id: Uuid, is_completed: bool) -> PmResult<Node> {
        let node = self.get_node(step_id)?;
        if node.node_type != NodeType::Step {
            return Err(PmError::Validation(
                "Позначати виконання вручну можна лише для атомарних кроків (Step)".into(),
            ));
        }
        self.clear_undo();
        let now_str = Utc::now().to_rfc3339();
        self.conn.execute(
            "UPDATE nodes SET is_completed = ?1, updated_at = ?2 WHERE id = ?3",
            params![i64::from(is_completed), now_str, step_id.to_string()],
        )?;
        self.get_node(step_id)
    }

    /// Computes `(completed_steps, total_steps)` across the entire subtree rooted at `node_id`.
    pub fn compute_progress(&self, node_id: Uuid) -> PmResult<Progress> {
        let (completed, total): (i64, i64) = self.conn.query_row(
            "WITH RECURSIVE sub(id, node_type, is_completed) AS (
                SELECT id, node_type, is_completed FROM nodes WHERE id = ?1
                UNION ALL
                SELECT n.id, n.node_type, n.is_completed
                FROM nodes n
                JOIN sub s ON n.parent_id = s.id
             )
             SELECT COALESCE(SUM(CASE WHEN node_type = 'step' AND is_completed = 1 THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN node_type = 'step' THEN 1 ELSE 0 END), 0)
             FROM sub",
            [node_id.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(Progress {
            completed: completed as u32,
            total: total as u32,
        })
    }

    /// Returns flattened DFS execution tree under `project_id` (excluding `project_id` itself).
    pub fn list_execution_tree(&self, project_id: Uuid) -> PmResult<Vec<TreeRow>> {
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
             ORDER BY n.position_rank ASC, n.created_at ASC, n.id ASC",
        )?;
        let nodes: Vec<Node> = stmt
            .query_map([project_id.to_string()], row_to_node)?
            .collect::<Result<_, _>>()?;

        let mut by_parent: HashMap<Uuid, Vec<Node>> = HashMap::new();
        for n in nodes {
            if let Some(pid) = n.parent_id {
                by_parent.entry(pid).or_default().push(n);
            }
        }

        let mut rows = Vec::new();
        fn walk(
            pm: &ProjectManager,
            parent_id: Uuid,
            depth: usize,
            by_parent: &HashMap<Uuid, Vec<Node>>,
            out: &mut Vec<TreeRow>,
        ) -> PmResult<()> {
            if let Some(children) = by_parent.get(&parent_id) {
                for child in children {
                    let progress = pm.compute_progress(child.id)?;
                    let child_count = by_parent.get(&child.id).map_or(0, Vec::len);
                    out.push(TreeRow {
                        node: child.clone(),
                        depth,
                        progress,
                        child_count,
                    });
                    walk(pm, child.id, depth + 1, by_parent, out)?;
                }
            }
            Ok(())
        }

        walk(self, project_id, 0, &by_parent, &mut rows)?;
        Ok(rows)
    }

    /// Manually reorders a node among its current siblings using `position_rank: f64`
    /// (`(prev + next) / 2.0`), automatically renormalizing in a transaction when gap `< 1e-9`.
    pub fn reorder_node(&mut self, node_id: Uuid, position: InsertPosition) -> PmResult<Node> {
        let node = self.get_node(node_id)?;
        self.clear_undo();

        let tx = self.conn.unchecked_transaction()?;
        let siblings = ranking::fetch_siblings(&tx, node.parent_id, false)?;
        let (new_rank, needs_renorm) = ranking::compute_target_rank(&siblings, node_id, position)?;
        let now_str = Utc::now().to_rfc3339();

        if needs_renorm {
            let ordered = ranking::build_ordered_ids_after_move(&siblings, node_id, position)?;
            ranking::renormalize_sibling_ids(&tx, &ordered)?;
            tx.execute(
                "UPDATE nodes SET updated_at = ?1 WHERE id = ?2",
                params![now_str, node_id.to_string()],
            )?;
        } else {
            tx.execute(
                "UPDATE nodes SET position_rank = ?1, updated_at = ?2 WHERE id = ?3",
                params![new_rank, now_str, node_id.to_string()],
            )?;
        }

        tx.commit()?;
        self.get_node(node_id)
    }

    /// Moves a node to a new parent (or root `None`) at `position`, validating the hierarchy
    /// matrix and preventing cycles.
    pub fn reparent_node(
        &mut self,
        node_id: Uuid,
        new_parent_id: Option<Uuid>,
        position: InsertPosition,
    ) -> PmResult<Node> {
        let node = self.get_node(node_id)?;
        let new_parent_type = match new_parent_id {
            Some(pid) => {
                if pid == node_id || self.is_descendant(node_id, pid)? {
                    return Err(PmError::CycleDetected);
                }
                Some(self.get_node(pid)?.node_type)
            }
            None => None,
        };

        if !NodeType::can_have_child(new_parent_type, node.node_type) {
            return Err(PmError::InvalidHierarchy {
                parent: new_parent_type,
                child: node.node_type,
            });
        }
        self.clear_undo();

        let now_str = Utc::now().to_rfc3339();
        let tx = self.conn.unchecked_transaction()?;
        let siblings = ranking::fetch_siblings(&tx, new_parent_id, false)?;
        let (new_rank, needs_renorm) = ranking::compute_target_rank(&siblings, node_id, position)?;

        tx.execute(
            "UPDATE nodes
             SET parent_id = ?1, in_basket = 0, position_rank = ?2, updated_at = ?3
             WHERE id = ?4",
            params![
                new_parent_id.map(|u| u.to_string()),
                new_rank,
                now_str,
                node_id.to_string()
            ],
        )?;

        if needs_renorm {
            let ordered = ranking::build_ordered_ids_after_move(&siblings, node_id, position)?;
            ranking::renormalize_sibling_ids(&tx, &ordered)?;
        }

        rebuild_search_index_tx(&tx)?;
        tx.commit()?;
        self.get_node(node_id)
    }

    /// Inspects the impact of deleting `node_id`, including whether "Promote children" is valid
    /// under the hierarchy matrix for `grandparent_id`.
    pub fn inspect_delete_impact(&self, node_id: Uuid) -> PmResult<DeleteImpact> {
        let node = self.get_node(node_id)?;
        let grandparent_type = match node.parent_id {
            Some(pid) => Some(self.get_node(pid)?.node_type),
            None => None,
        };

        let mut stmt = self
            .conn
            .prepare("SELECT node_type FROM nodes WHERE parent_id = ?1")?;
        let direct_types: Vec<NodeType> = stmt
            .query_map([node_id.to_string()], |r| r.get::<_, String>(0))?
            .map(|res| NodeType::from_db(&res?))
            .collect::<PmResult<Vec<_>>>()?;

        let total_descendants: i64 = self.conn.query_row(
            "WITH RECURSIVE sub(id, depth) AS (
                SELECT id, 0 FROM nodes WHERE id = ?1
                UNION ALL
                SELECT n.id, s.depth + 1 FROM nodes n JOIN sub s ON n.parent_id = s.id
             )
             SELECT COUNT(*) FROM sub WHERE depth > 0",
            [node_id.to_string()],
            |r| r.get(0),
        )?;

        let mut can_promote = true;
        let mut promote_block_reason = None;
        for child_type in &direct_types {
            if !NodeType::can_have_child(grandparent_type, *child_type) {
                can_promote = false;
                promote_block_reason = Some(match grandparent_type {
                    None => format!(
                        "Неможливо підняти елемент типу «{}» на верхній рівень — у корені можуть бути лише Ідеї",
                        child_type.label_uk()
                    ),
                    Some(gp) => format!(
                        "Елемент типу «{}» не може бути дочірнім для «{}»",
                        child_type.label_uk(),
                        gp.label_uk()
                    ),
                });
                break;
            }
        }

        Ok(DeleteImpact {
            node_id,
            node_type: node.node_type,
            direct_children: direct_types.len(),
            total_descendants: total_descendants as usize,
            can_promote,
            promote_block_reason,
        })
    }

    /// Instantly deletes an atomic `Step` and places it into the single-level session Undo buffer.
    pub fn delete_step(&mut self, step_id: Uuid) -> PmResult<DeletedStepUndo> {
        let node = self.get_node(step_id)?;
        if node.node_type != NodeType::Step {
            return Err(PmError::Validation(
                "Миттєве видалення з Undo підтримується лише для атомарних кроків (Step)".into(),
            ));
        }

        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM nodes WHERE id = ?1", [step_id.to_string()])?;
        delete_doc(&tx, step_id, SearchDocKind::Node)?;
        tx.commit()?;

        let undo = DeletedStepUndo { node };
        self.last_deleted_step = Some(undo.clone());
        Ok(undo)
    }

    /// Restores the last deleted atomic `Step` (including its `turn_id`) if its parent still exists.
    pub fn undo_last_step_delete(&mut self) -> PmResult<Node> {
        let Some(undo) = self.last_deleted_step.take() else {
            return Err(PmError::NothingToUndo);
        };
        let n = undo.node;
        if let Some(pid) = n.parent_id
            && self.get_node(pid).is_err()
        {
            return Err(PmError::UndoParentMissing(pid));
        }
        let owner_project = match n.parent_id {
            Some(pid) => self.find_owning_project_id(pid)?,
            None => None,
        };

        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO nodes (id, parent_id, node_type, title, short_description,
                                in_basket, is_completed, position_rank, turn_id, created_at, updated_at)
             VALUES (?1, ?2, 'step', ?3, ?4, 0, ?5, ?6, ?7, ?8, ?9)",
            params![
                n.id.to_string(),
                n.parent_id.map(|u| u.to_string()),
                n.title,
                n.short_description,
                i64::from(n.is_completed),
                n.position_rank,
                n.turn_id.map(|u| u.to_string()),
                n.created_at.to_rfc3339(),
                n.updated_at.to_rfc3339(),
            ],
        )?;
        upsert_doc(
            &tx,
            n.id,
            SearchDocKind::Node,
            owner_project,
            &n.title,
            &n.short_description,
        )?;
        tx.commit()?;

        self.get_node(n.id)
    }

    /// Deletes any node safely (`Step` -> `delete_step` with Undo; parents require strategy).
    pub fn delete_node(
        &mut self,
        node_id: Uuid,
        strategy: Option<DeleteStrategy>,
    ) -> PmResult<()> {
        let impact = self.inspect_delete_impact(node_id)?;
        if impact.node_type == NodeType::Step {
            self.delete_step(node_id)?;
            return Ok(());
        }

        if impact.direct_children == 0 {
            self.clear_undo();
            let tx = self.conn.unchecked_transaction()?;
            tx.execute("DELETE FROM nodes WHERE id = ?1", [node_id.to_string()])?;
            rebuild_search_index_tx(&tx)?;
            tx.commit()?;
            return Ok(());
        }

        let strategy = strategy.ok_or(PmError::DeleteStrategyRequired)?;
        let node = self.get_node(node_id)?;

        match strategy {
            DeleteStrategy::DeleteWithChildren => {
                self.clear_undo();
                let tx = self.conn.unchecked_transaction()?;
                tx.execute("DELETE FROM nodes WHERE id = ?1", [node_id.to_string()])?;
                rebuild_search_index_tx(&tx)?;
                tx.commit()?;
            }
            DeleteStrategy::PromoteChildren => {
                if !impact.can_promote {
                    return Err(PmError::PromoteNotAllowed(
                        impact
                            .promote_block_reason
                            .unwrap_or_else(|| "Порушення правил ієрархії".into()),
                    ));
                }
                self.clear_undo();

                let now_str = Utc::now().to_rfc3339();
                let tx = self.conn.unchecked_transaction()?;

                let mut stmt = tx.prepare(
                    "SELECT id FROM nodes
                     WHERE parent_id = ?1
                     ORDER BY position_rank ASC, created_at ASC, id ASC",
                )?;
                let child_ids: Vec<Uuid> = stmt
                    .query_map([node_id.to_string()], |r| r.get::<_, String>(0))?
                    .map(|res| parse_uuid(&res?))
                    .collect::<PmResult<Vec<_>>>()?;
                drop(stmt);

                let mut next_rank = ranking::next_append_rank(&tx, node.parent_id, false)?;
                let grandparent_str = node.parent_id.map(|u| u.to_string());
                for cid in child_ids {
                    tx.execute(
                        "UPDATE nodes
                         SET parent_id = ?1, in_basket = 0, position_rank = ?2, updated_at = ?3
                         WHERE id = ?4",
                        params![grandparent_str, next_rank, now_str, cid.to_string()],
                    )?;
                    next_rank += ranking::RANK_STEP;
                }

                tx.execute("DELETE FROM nodes WHERE id = ?1", [node_id.to_string()])?;
                rebuild_search_index_tx(&tx)?;
                tx.commit()?;
            }
        }
        Ok(())
    }

    fn is_descendant(&self, ancestor_id: Uuid, candidate_id: Uuid) -> PmResult<bool> {
        let found: i64 = self.conn.query_row(
            "WITH RECURSIVE sub(id) AS (
                SELECT id FROM nodes WHERE parent_id = ?1
                UNION ALL
                SELECT n.id FROM nodes n JOIN sub s ON n.parent_id = s.id
             )
             SELECT COUNT(*) FROM sub WHERE id = ?2",
            params![ancestor_id.to_string(), candidate_id.to_string()],
            |r| r.get(0),
        )?;
        Ok(found > 0)
    }
}

/// Atomically creates `Виток 1: Основа` for a newly created Idea inside the same transaction.
pub(crate) fn insert_initial_turn(
    conn: &Connection,
    project_id: Uuid,
    now_str: &str,
) -> PmResult<Uuid> {
    let turn_id = Uuid::now_v7();
    conn.execute(
        "INSERT INTO idea_turns
            (id, project_id, turn_number, title, goal, status, summary,
             alive_criteria, version_tag, resume_note, focus_step_id, created_at, completed_at)
         VALUES (?1, ?2, 1, 'Основа', '', 'active', '', '', '', '', NULL, ?3, NULL)",
        params![turn_id.to_string(), project_id.to_string(), now_str],
    )?;
    Ok(turn_id)
}
