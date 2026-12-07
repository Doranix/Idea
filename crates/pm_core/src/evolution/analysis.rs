use chrono::Utc;
use rusqlite::{OptionalExtension, params};
use uuid::Uuid;

use crate::error::{PmError, PmResult};
use crate::evolution::{
    ContourBucket, ContourItem, ContourKind, DilemmaOption, DilemmaStatus, IdeaAnalogue,
    IdeaDilemma, default_option_id,
};
use crate::manager::{ProjectManager, parse_dt, parse_uuid};
use crate::models::Node;

impl ProjectManager {
    // --- Analogue Dissection ("Розбір аналогів") ---

    pub fn list_analogues(&self, project_id: Uuid) -> PmResult<Vec<IdeaAnalogue>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, project_id, name, take_good, reject_bad, my_edge, created_at, updated_at
             FROM idea_analogues
             WHERE project_id = ?1
             ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map([project_id.to_string()], |row| {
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
        Ok(out)
    }

    pub fn create_analogue(
        &mut self,
        project_id: Uuid,
        name: &str,
        take_good: &str,
        reject_bad: &str,
        my_edge: &str,
    ) -> PmResult<IdeaAnalogue> {
        let name = name.trim();
        if name.is_empty() {
            return Err(PmError::Validation(
                "Назва аналога не може бути порожньою".into(),
            ));
        }
        let id = Uuid::now_v7();
        let now = Utc::now();
        let now_str = now.to_rfc3339();
        self.conn.execute(
            "INSERT INTO idea_analogues
                (id, project_id, name, take_good, reject_bad, my_edge, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
            params![
                id.to_string(),
                project_id.to_string(),
                name,
                take_good.trim(),
                reject_bad.trim(),
                my_edge.trim(),
                now_str,
            ],
        )?;
        self.reindex_project_evolution_fts(project_id)?;
        Ok(IdeaAnalogue {
            id,
            project_id,
            name: name.to_string(),
            take_good: take_good.trim().to_string(),
            reject_bad: reject_bad.trim().to_string(),
            my_edge: my_edge.trim().to_string(),
            created_at: now,
            updated_at: now,
        })
    }

    pub fn delete_analogue(&mut self, analogue_id: Uuid) -> PmResult<()> {
        let pid: Option<String> = self
            .conn
            .query_row(
                "SELECT project_id FROM idea_analogues WHERE id = ?1",
                [analogue_id.to_string()],
                |row| row.get(0),
            )
            .optional()?;
        self.conn.execute(
            "DELETE FROM idea_analogues WHERE id = ?1",
            [analogue_id.to_string()],
        )?;
        if let Some(pid_s) = pid {
            self.reindex_project_evolution_fts(parse_uuid(&pid_s)?)?;
        }
        Ok(())
    }

    // --- Capability Contour (Вміє / Принципово НЕ робить / Моя фішка) ---

    pub fn list_contour_items(&self, project_id: Uuid) -> PmResult<Vec<ContourItem>> {
        let mut stmt = self.conn.prepare(
            "SELECT c.id, c.project_id, c.turn_id, c.kind, c.bucket, c.text,
                    c.source_analogue_id, c.linked_step_id, COALESCE(n.is_completed, 0), c.created_at
             FROM idea_contour_items c
             LEFT JOIN nodes n ON n.id = c.linked_step_id
             WHERE c.project_id = ?1
             ORDER BY CASE c.bucket WHEN 'active_turn' THEN 0 ELSE 1 END, c.created_at ASC",
        )?;
        let rows = stmt.query_map([project_id.to_string()], |row| {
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
            let (id, pid, tid, kind_s, bucket_s, text, aid, sid, done, cr) = r?;
            out.push(ContourItem {
                id: parse_uuid(&id)?,
                project_id: parse_uuid(&pid)?,
                turn_id: tid.as_deref().map(parse_uuid).transpose()?,
                kind: ContourKind::from_db(&kind_s)?,
                bucket: ContourBucket::from_db(&bucket_s),
                text,
                source_analogue_id: aid.as_deref().map(parse_uuid).transpose()?,
                linked_step_id: sid.as_deref().map(parse_uuid).transpose()?,
                linked_step_completed: done != 0,
                created_at: parse_dt(&cr)?,
            });
        }
        Ok(out)
    }

    pub fn add_contour_item(
        &mut self,
        project_id: Uuid,
        kind: ContourKind,
        text: &str,
        source_analogue_id: Option<Uuid>,
    ) -> PmResult<ContourItem> {
        let cleaned = text.trim();
        if cleaned.is_empty() {
            return Err(PmError::Validation("Текст пункту не може бути порожнім".into()));
        }
        let active = self.ensure_active_turn(project_id)?;
        let id = Uuid::now_v7();
        let now = Utc::now();
        self.conn.execute(
            "INSERT INTO idea_contour_items
                (id, project_id, turn_id, kind, bucket, text, source_analogue_id, linked_step_id, created_at)
             VALUES (?1, ?2, ?3, ?4, 'active_turn', ?5, ?6, NULL, ?7)",
            params![
                id.to_string(),
                project_id.to_string(),
                active.id.to_string(),
                kind.as_str(),
                cleaned,
                source_analogue_id.map(|u| u.to_string()),
                now.to_rfc3339(),
            ],
        )?;
        self.reindex_project_evolution_fts(project_id)?;
        Ok(ContourItem {
            id,
            project_id,
            turn_id: Some(active.id),
            kind,
            bucket: ContourBucket::ActiveTurn,
            text: cleaned.to_string(),
            source_analogue_id,
            linked_step_id: None,
            linked_step_completed: false,
            created_at: now,
        })
    }

    /// Moves a capability between «Беру зараз» (`ActiveTurn`) and «На майбутнє» (`Future`).
    pub fn set_contour_bucket(&mut self, item_id: Uuid, bucket: ContourBucket) -> PmResult<()> {
        self.conn.execute(
            "UPDATE idea_contour_items SET bucket = ?1 WHERE id = ?2",
            params![bucket.as_str(), item_id.to_string()],
        )?;
        Ok(())
    }

    /// Solo-companion «Я застряг → Спростити виток» action:
    /// gently moves unstarted capabilities (without a linked step) into «На майбутнє».
    pub fn defer_unstarted_capabilities(&mut self, project_id: Uuid) -> PmResult<usize> {
        let count = self.conn.execute(
            "UPDATE idea_contour_items
             SET bucket = 'future'
             WHERE project_id = ?1
               AND kind = 'capability'
               AND bucket = 'active_turn'
               AND linked_step_id IS NULL",
            [project_id.to_string()],
        )?;
        Ok(count)
    }

    pub fn delete_contour_item(&mut self, item_id: Uuid) -> PmResult<()> {
        let pid: Option<String> = self
            .conn
            .query_row(
                "SELECT project_id FROM idea_contour_items WHERE id = ?1",
                [item_id.to_string()],
                |row| row.get(0),
            )
            .optional()?;
        self.conn.execute(
            "DELETE FROM idea_contour_items WHERE id = ?1",
            [item_id.to_string()],
        )?;
        if let Some(pid_s) = pid {
            self.reindex_project_evolution_fts(parse_uuid(&pid_s)?)?;
        }
        Ok(())
    }

    /// One-click conversion of a Capability into a concrete Step in the active Turn
    /// (zero manual rewriting between brainstorming and execution!).
    pub fn convert_capability_to_step(&mut self, contour_item_id: Uuid) -> PmResult<Node> {
        let (pid_s, text, existing_step): (String, String, Option<String>) = self.conn.query_row(
            "SELECT project_id, text, linked_step_id FROM idea_contour_items WHERE id = ?1",
            [contour_item_id.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        let project_id = parse_uuid(&pid_s)?;
        if let Some(step_s) = existing_step {
            let sid = parse_uuid(&step_s)?;
            if let Ok(existing) = self.get_node(sid) {
                return Ok(existing);
            }
        }
        let step = self.create_turn_step(project_id, &text)?;
        self.conn.execute(
            "UPDATE idea_contour_items SET linked_step_id = ?1 WHERE id = ?2",
            params![step.id.to_string(), contour_item_id.to_string()],
        )?;
        Ok(step)
    }

    // --- Dilemma Laboratory ("Лабораторія дилем — А чи Б?") ---

    pub fn list_dilemmas(&self, project_id: Uuid) -> PmResult<Vec<IdeaDilemma>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, project_id, turn_id, question, options_json, status,
                    chosen_option_id, chosen_option, rationale, created_at, updated_at
             FROM idea_dilemmas
             WHERE project_id = ?1
             ORDER BY CASE status WHEN 'open' THEN 0 ELSE 1 END, created_at DESC",
        )?;
        let rows = stmt.query_map([project_id.to_string()], |row| {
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
            let (id, pid, tid, question, opts_json, status_s, chosen_id, chosen, rationale, cr, up) =
                r?;
            let options: Vec<DilemmaOption> =
                serde_json::from_str(&opts_json).unwrap_or_default();
            // Resolve current display label by stable option ID if available
            let resolved_label = if !chosen_id.is_empty() {
                options
                    .iter()
                    .find(|o| o.id == chosen_id)
                    .map(|o| o.label.clone())
                    .unwrap_or(chosen)
            } else {
                chosen
            };
            out.push(IdeaDilemma {
                id: parse_uuid(&id)?,
                project_id: parse_uuid(&pid)?,
                turn_id: tid.as_deref().map(parse_uuid).transpose()?,
                question,
                options,
                status: DilemmaStatus::from_db(&status_s),
                chosen_option_id: chosen_id,
                chosen_option: resolved_label,
                rationale,
                created_at: parse_dt(&cr)?,
                updated_at: parse_dt(&up)?,
            });
        }
        Ok(out)
    }

    pub fn create_dilemma(
        &mut self,
        project_id: Uuid,
        question: &str,
        options: Vec<DilemmaOption>,
    ) -> PmResult<IdeaDilemma> {
        let question = question.trim();
        if question.is_empty() {
            return Err(PmError::Validation("Питання дилеми не може бути порожнім".into()));
        }
        let cleaned_opts: Vec<DilemmaOption> = options
            .into_iter()
            .filter(|o| !o.label.trim().is_empty())
            .map(|o| DilemmaOption {
                id: if o.id.trim().is_empty() {
                    default_option_id()
                } else {
                    o.id
                },
                label: o.label.trim().to_string(),
                pros: o.pros.trim().to_string(),
                cost: o.cost.trim().to_string(),
            })
            .collect();
        let opts_json = serde_json::to_string(&cleaned_opts).unwrap_or_else(|_| "[]".into());
        let active = self.ensure_active_turn(project_id)?;
        let id = Uuid::now_v7();
        let now = Utc::now();
        let now_str = now.to_rfc3339();

        self.conn.execute(
            "INSERT INTO idea_dilemmas
                (id, project_id, turn_id, question, options_json, status,
                 chosen_option_id, chosen_option, rationale, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 'open', '', '', '', ?6, ?6)",
            params![
                id.to_string(),
                project_id.to_string(),
                active.id.to_string(),
                question,
                opts_json,
                now_str,
            ],
        )?;
        self.reindex_project_evolution_fts(project_id)?;

        Ok(IdeaDilemma {
            id,
            project_id,
            turn_id: Some(active.id),
            question: question.to_string(),
            options: cleaned_opts,
            status: DilemmaStatus::Open,
            chosen_option_id: String::new(),
            chosen_option: String::new(),
            rationale: String::new(),
            created_at: now,
            updated_at: now,
        })
    }

    pub fn resolve_dilemma(
        &mut self,
        dilemma_id: Uuid,
        chosen_id_or_label: &str,
        rationale: &str,
    ) -> PmResult<()> {
        let needle = chosen_id_or_label.trim();
        if needle.is_empty() {
            return Err(PmError::Validation("Обери варіант-переможець".into()));
        }

        let (pid_s, opts_json): (String, String) = self.conn.query_row(
            "SELECT project_id, options_json FROM idea_dilemmas WHERE id = ?1",
            [dilemma_id.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let options: Vec<DilemmaOption> = serde_json::from_str(&opts_json).unwrap_or_default();
        let (chosen_id, chosen_label) = if let Some(opt) = options
            .iter()
            .find(|o| o.id == needle || o.label == needle)
        {
            (opt.id.clone(), opt.label.clone())
        } else {
            (String::new(), needle.to_string())
        };

        let now_str = Utc::now().to_rfc3339();
        self.conn.execute(
            "UPDATE idea_dilemmas
             SET status = 'resolved', chosen_option_id = ?1, chosen_option = ?2, rationale = ?3, updated_at = ?4
             WHERE id = ?5",
            params![
                chosen_id,
                chosen_label,
                rationale.trim(),
                now_str,
                dilemma_id.to_string()
            ],
        )?;
        self.reindex_project_evolution_fts(parse_uuid(&pid_s)?)?;
        Ok(())
    }

    pub fn reopen_dilemma(&mut self, dilemma_id: Uuid) -> PmResult<()> {
        let now_str = Utc::now().to_rfc3339();
        self.conn.execute(
            "UPDATE idea_dilemmas
             SET status = 'open', updated_at = ?1
             WHERE id = ?2",
            params![now_str, dilemma_id.to_string()],
        )?;
        if let Ok(Some(pid_s)) = self
            .conn
            .query_row(
                "SELECT project_id FROM idea_dilemmas WHERE id = ?1",
                [dilemma_id.to_string()],
                |r| r.get::<_, String>(0),
            )
            .optional()
        {
            self.reindex_project_evolution_fts(parse_uuid(&pid_s)?)?;
        }
        Ok(())
    }

    pub fn delete_dilemma(&mut self, dilemma_id: Uuid) -> PmResult<()> {
        let pid: Option<String> = self
            .conn
            .query_row(
                "SELECT project_id FROM idea_dilemmas WHERE id = ?1",
                [dilemma_id.to_string()],
                |row| row.get(0),
            )
            .optional()?;
        self.conn.execute(
            "DELETE FROM idea_dilemmas WHERE id = ?1",
            [dilemma_id.to_string()],
        )?;
        if let Some(pid_s) = pid {
            self.reindex_project_evolution_fts(parse_uuid(&pid_s)?)?;
        }
        Ok(())
    }

}
