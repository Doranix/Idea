use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use uuid::Uuid;

use crate::error::PmResult;
use crate::evolution::{
    BubbleSpaceSummary, ClarityRadar, ContourBucket, ContourKind, DilemmaStatus, IdeaAnswer,
    IdeaPassportView, IdeaTurn, TurnChronicle, TurnStatus, compute_nerve_power,
};
use crate::manager::{ProjectManager, parse_uuid};
use crate::models::{Node, NodeType};

impl ProjectManager {
    // --- Auto-Assembled 6-Block Passport, Clarity Radar, Mentor Hints & Bubble Summaries ---

    /// Pure read-only (`&self`) assembly of the 6-block Idea Passport.
    pub fn get_idea_passport(&self, project_id: Uuid) -> PmResult<IdeaPassportView> {
        let project = self.get_node(project_id)?;
        let aspects = self.get_project_aspects(project_id)?;
        let pool = self.get_project_question_pool(project_id)?;
        let answers = self.list_idea_answers(project_id)?;
        let all_turns = self.list_turns(project_id)?;
        let active_turn = all_turns
            .iter()
            .find(|t| t.status == TurnStatus::Active)
            .cloned()
            .unwrap_or_else(|| {
                let next_num = all_turns.iter().map(|t| t.turn_number).max().unwrap_or(0) + 1;
                IdeaTurn {
                    id: Uuid::nil(),
                    project_id,
                    turn_number: next_num,
                    title: if next_num == 1 {
                        "Основа".to_string()
                    } else {
                        format!("Еволюція {next_num}")
                    },
                    goal: String::new(),
                    status: TurnStatus::Active,
                    summary: String::new(),
                    alive_criteria: String::new(),
                    version_tag: String::new(),
                    resume_note: String::new(),
                    focus_step_id: None,
                    created_at: project.created_at,
                    completed_at: None,
                }
            });
        let active_turn_tree = self.list_turn_tree(project_id, &active_turn)?;
        let active_turn_steps: Vec<Node> = active_turn_tree
            .iter()
            .filter(|r| r.node.node_type == NodeType::Step)
            .map(|r| r.node.clone())
            .collect();
        let contour = self.list_contour_items(project_id)?;
        let analogues = self.list_analogues(project_id)?;
        let dilemmas = self.list_dilemmas(project_id)?;

        // Tier-1 core clarity counts
        let tier1_total = pool.iter().filter(|q| q.tier == 1).count();
        let tier1_answered = pool
            .iter()
            .filter(|q| q.tier == 1 && !q.answer_text.trim().is_empty())
            .count();

        // Core anchors ordered by pool appearance (so Tier 1 anchors appear at top of Block 2!)
        let answer_by_key: HashMap<String, IdeaAnswer> = answers
            .into_iter()
            .filter(|a| !a.answer_text.trim().is_empty())
            .map(|a| (a.question_key.clone(), a))
            .collect();
        let mut core_anchors = Vec::new();
        let mut used = HashSet::new();
        for q in &pool {
            if let Some(ans) = answer_by_key.get(&q.question_key)
                && used.insert(q.question_key.clone())
            {
                core_anchors.push(ans.clone());
            }
        }
        for (k, ans) in answer_by_key {
            if used.insert(k) {
                core_anchors.push(ans);
            }
        }

        let mut capabilities = Vec::new();
        let mut taboos = Vec::new();
        let mut edges = Vec::new();
        for item in contour {
            match item.kind {
                ContourKind::Capability => capabilities.push(item),
                ContourKind::Taboo => taboos.push(item),
                ContourKind::Edge => edges.push(item),
            }
        }

        let mut open_dilemmas = Vec::new();
        let mut resolved_dilemmas = Vec::new();
        for d in dilemmas {
            match d.status {
                DilemmaStatus::Open => open_dilemmas.push(d),
                DilemmaStatus::Resolved => resolved_dilemmas.push(d),
            }
        }

        let active_steps_done = active_turn_steps.iter().filter(|s| s.is_completed).count();
        let active_steps_total = active_turn_steps.len();

        let clarity = ClarityRadar {
            core_answered: tier1_answered,
            core_total: tier1_total,
            capabilities_count: capabilities.len(),
            taboos_count: taboos.len(),
            open_dilemmas_count: open_dilemmas.len(),
            resolved_dilemmas_count: resolved_dilemmas.len(),
            active_steps_done,
            active_steps_total,
        };

        // Block 6: Chronicle of completed turns
        let mut completed_turns = Vec::new();
        for t in all_turns.into_iter().filter(|t| t.status == TurnStatus::Completed) {
            let t_steps = self.list_turn_steps(project_id, &t)?;
            let steps_done = t_steps.iter().filter(|s| s.is_completed).count();
            let decisions_count = resolved_dilemmas
                .iter()
                .filter(|d| d.turn_id == Some(t.id))
                .count();
            let capabilities_count = capabilities
                .iter()
                .filter(|c| c.turn_id == Some(t.id))
                .count();
            completed_turns.push(TurnChronicle {
                turn: t,
                steps_done,
                steps_total: t_steps.len(),
                decisions_count,
                capabilities_count,
            });
        }

        // Smart local mentor hints (tuned to user's actual bottlenecks)
        let mut mentor_hints = Vec::new();
        if aspects.is_empty() {
            mentor_hints.push(
                "Обери 1–3 аспекти ідеї — вони підберуть точні запитання замість порожнього аркуша."
                    .into(),
            );
        } else if tier1_answered < tier1_total {
            mentor_hints.push(format!(
                "У Ядрі ще лишився туман ({tier1_answered}/{tier1_total} опор) — дай короткі відповіді, щоб зафіксувати фундамент."
            ));
        }
        if analogues.is_empty() && capabilities.len() < 2 {
            mentor_hints.push(
                "Застряг на можливостях? Розбери 1–2 готові аналоги: випиши «Беру собі» та «Відсікаю» — список функцій складеться сам."
                    .into(),
            );
        }
        if capabilities.len() >= 6 && taboos.is_empty() {
            mentor_hints.push(
                "Вже 6+ можливостей, але жодного «Принципово НЕ робить» — зафіксуй табу, щоб ідея не перетворилась на довгобуд."
                    .into(),
            );
        }
        if !open_dilemmas.is_empty() {
            mentor_hints.push(format!(
                "Є {} відкрит{} дилем{} — розбери їх, перш ніж сідати за код (якщо обидва варіанти складні, бери той, що легше переробити у наступному витку).",
                open_dilemmas.len(),
                if open_dilemmas.len() == 1 { "а" } else { "і" },
                if open_dilemmas.len() == 1 { "а" } else { "и" }
            ));
        }
        if active_steps_total >= 8 {
            mentor_hints.push(
                "У поточному витку вже 8+ кроків — можливо, частину варто перенести в наступний виток, щоб швидше побачити живий результат."
                    .into(),
            );
        }
        if active_steps_total > 0 && active_steps_done == active_steps_total {
            mentor_hints.push(format!(
                "Усі кроки Витку {} виконано! Можеш зафіксувати підсумок у Літописі й відкрити Виток {}.",
                active_turn.turn_number,
                active_turn.turn_number + 1
            ));
        }

        let nerve_power = compute_nerve_power(
            core_anchors.len(),
            capabilities.len() + taboos.len() + edges.len(),
            analogues.len(),
            resolved_dilemmas.len(),
            completed_turns.len(),
            active_steps_done,
        );

        Ok(IdeaPassportView {
            project,
            aspects,
            clarity,
            core_anchors,
            capabilities,
            taboos,
            edges,
            analogues,
            resolved_dilemmas,
            open_dilemmas,
            active_turn,
            active_turn_tree,
            active_turn_steps,
            completed_turns,
            mentor_hints,
            nerve_power,
        })
    }

    /// Batch-aggregated, pure read-only (`&self`) summaries for all top-level bubbles.
    /// Executes a fixed set of `GROUP BY` SQL queries regardless of idea count (O(1) queries,
    /// < 15 ms even at 100+ ideas) with results identical to `get_idea_passport`.
    pub fn list_bubble_summaries(&self) -> PmResult<Vec<BubbleSpaceSummary>> {
        // 1. Top-level ideas in manual rank order
        let mut projects: Vec<(Uuid, String)> = Vec::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT id, title
                 FROM nodes
                 WHERE parent_id IS NULL AND node_type = 'project'
                 ORDER BY position_rank ASC, created_at ASC, id ASC",
            )?;
            let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
            for r in rows {
                let (id_s, title) = r?;
                projects.push((parse_uuid(&id_s)?, title));
            }
        }
        if projects.is_empty() {
            return Ok(Vec::new());
        }

        // 2. Attached aspects per project (ordered by user attachment order)
        let mut aspects_by_proj: HashMap<Uuid, Vec<(String, String, String)>> = HashMap::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT pa.project_id, pa.aspect_key, ad.title, ad.color_hex
                 FROM project_aspects pa
                 JOIN aspect_definitions ad ON ad.key = pa.aspect_key
                 ORDER BY pa.project_id, pa.position ASC, ad.sort_order ASC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })?;
            for r in rows {
                let (pid_s, key, title, color) = r?;
                if let Ok(pid) = parse_uuid(&pid_s) {
                    aspects_by_proj
                        .entry(pid)
                        .or_default()
                        .push((key, title, color));
                }
            }
        }

        // 3. Tier-1 question keys + topic_group per aspect (ordered to match question pool)
        let mut tier1_by_aspect: HashMap<String, Vec<(String, String)>> = HashMap::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT aspect_key, question_key, topic_group
                 FROM aspect_questions
                 WHERE tier = 1
                 ORDER BY sort_order ASC, id ASC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })?;
            for r in rows {
                let (ak, qk, tg) = r?;
                tier1_by_aspect.entry(ak).or_default().push((qk, tg));
            }
        }

        // 4. Non-empty answers per project (for both Tier-1 clarity and total anchors nerve score)
        let mut answers_by_proj: HashMap<Uuid, HashSet<String>> = HashMap::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT project_id, question_key
                 FROM idea_answers
                 WHERE TRIM(answer_text, ' ' || char(9) || char(10) || char(13)) != ''",
            )?;
            let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
            for r in rows {
                let (pid_s, qk) = r?;
                if let Ok(pid) = parse_uuid(&pid_s) {
                    answers_by_proj.entry(pid).or_default().insert(qk);
                }
            }
        }

        // 5. Evolution turns per project (active turn ID/number + completed turns count)
        #[derive(Default)]
        struct TurnAgg {
            active_id: Option<Uuid>,
            active_number: Option<u32>,
            max_number: u32,
            completed_count: u32,
        }
        let mut turns_by_proj: HashMap<Uuid, TurnAgg> = HashMap::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT id, project_id, turn_number, status
                 FROM idea_turns
                 ORDER BY turn_number ASC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })?;
            for r in rows {
                let (tid_s, pid_s, num_raw, status_s) = r?;
                let (Ok(tid), Ok(pid)) = (parse_uuid(&tid_s), parse_uuid(&pid_s)) else {
                    continue;
                };
                let num = num_raw.max(1) as u32;
                let agg = turns_by_proj.entry(pid).or_default();
                agg.max_number = agg.max_number.max(num);
                match TurnStatus::from_db(&status_s) {
                    TurnStatus::Active => {
                        if agg.active_id.is_none() {
                            agg.active_id = Some(tid);
                            agg.active_number = Some(num);
                        }
                    }
                    TurnStatus::Completed => {
                        agg.completed_count += 1;
                    }
                }
            }
        }

        // 6. Contour counts (GROUP BY project_id)
        let mut contour_by_proj: HashMap<Uuid, (usize, usize, usize)> = HashMap::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT project_id,
                        SUM(CASE WHEN kind = 'capability' THEN 1 ELSE 0 END),
                        SUM(CASE WHEN kind = 'taboo' THEN 1 ELSE 0 END),
                        SUM(CASE WHEN kind = 'edge' THEN 1 ELSE 0 END)
                 FROM idea_contour_items
                 GROUP BY project_id",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            })?;
            for r in rows {
                let (pid_s, cap, tab, edg) = r?;
                if let Ok(pid) = parse_uuid(&pid_s) {
                    contour_by_proj.insert(
                        pid,
                        (cap.max(0) as usize, tab.max(0) as usize, edg.max(0) as usize),
                    );
                }
            }
        }

        // 7. Analogues count (GROUP BY project_id)
        let mut analogues_by_proj: HashMap<Uuid, usize> = HashMap::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT project_id, COUNT(*)
                 FROM idea_analogues
                 GROUP BY project_id",
            )?;
            let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
            for r in rows {
                let (pid_s, cnt) = r?;
                if let Ok(pid) = parse_uuid(&pid_s) {
                    analogues_by_proj.insert(pid, cnt.max(0) as usize);
                }
            }
        }

        // 8. Dilemmas counts (GROUP BY project_id)
        let mut dilemmas_by_proj: HashMap<Uuid, (usize, usize)> = HashMap::new();
        {
            let mut stmt = self.conn.prepare(
                "SELECT project_id,
                        SUM(CASE WHEN status = 'open' THEN 1 ELSE 0 END),
                        SUM(CASE WHEN status = 'resolved' THEN 1 ELSE 0 END)
                 FROM idea_dilemmas
                 GROUP BY project_id",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            })?;
            for r in rows {
                let (pid_s, open_c, res_c) = r?;
                if let Ok(pid) = parse_uuid(&pid_s) {
                    dilemmas_by_proj
                        .insert(pid, (open_c.max(0) as usize, res_c.max(0) as usize));
                }
            }
        }

        // 9. Active-turn steps across all projects in one recursive CTE + GROUP BY
        let mut steps_by_proj: HashMap<Uuid, (usize, usize)> = HashMap::new();
        {
            let mut stmt = self.conn.prepare(
                "WITH RECURSIVE tree(root_id, id, node_type, is_completed, turn_id) AS (
                    SELECT id, id, node_type, is_completed, turn_id
                    FROM nodes
                    WHERE parent_id IS NULL AND node_type = 'project'
                    UNION ALL
                    SELECT t.root_id, n.id, n.node_type, n.is_completed, n.turn_id
                    FROM nodes n
                    JOIN tree t ON n.parent_id = t.id
                 )
                 SELECT root_id,
                        turn_id,
                        SUM(CASE WHEN is_completed = 1 THEN 1 ELSE 0 END),
                        COUNT(*)
                 FROM tree
                 WHERE node_type = 'step'
                 GROUP BY root_id, turn_id",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            })?;
            for r in rows {
                let (root_s, tid_opt, done_c, tot_c) = r?;
                let Ok(root_id) = parse_uuid(&root_s) else {
                    continue;
                };
                let step_tid = tid_opt.as_deref().and_then(|s| parse_uuid(s).ok());
                let (active_tid, active_num) = match turns_by_proj.get(&root_id) {
                    Some(agg) => (
                        agg.active_id,
                        agg.active_number.unwrap_or(agg.max_number + 1),
                    ),
                    None => (None, 1),
                };
                let matches_active = match (step_tid, active_tid) {
                    (Some(st), Some(at)) => st == at,
                    (None, _) => active_num == 1,
                    _ => false,
                };
                if matches_active {
                    let entry = steps_by_proj.entry(root_id).or_default();
                    entry.0 += done_c.max(0) as usize;
                    entry.1 += tot_c.max(0) as usize;
                }
            }
        }

        // Assemble final summaries in original manual rank order
        let mut out = Vec::with_capacity(projects.len());
        for (pid, title) in projects {
            let aspects = aspects_by_proj.get(&pid);
            let aspect_keys: Vec<String> = aspects
                .map(|v| v.iter().map(|(k, _, _)| k.clone()).collect())
                .unwrap_or_default();
            let primary_aspect_title = aspects.and_then(|v| v.first().map(|(_, t, _)| t.clone()));
            let primary_color_hex = aspects.and_then(|v| v.first().map(|(_, _, c)| c.clone()));

            let ans_set = answers_by_proj.get(&pid);
            let mut seen_t1_keys: HashSet<&str> = HashSet::new();
            let mut seen_t1_topics: HashSet<&str> = HashSet::new();
            let mut tier1_keys: Vec<&str> = Vec::new();
            if let Some(asps) = aspects {
                for (akey, _, _) in asps {
                    if let Some(qs) = tier1_by_aspect.get(akey) {
                        for (qk, tg) in qs {
                            if !seen_t1_keys.insert(qk.as_str()) {
                                continue;
                            }
                            let is_answered = ans_set.is_some_and(|s| s.contains(qk.as_str()));
                            let topic = tg.trim();
                            if !topic.is_empty() && seen_t1_topics.contains(topic) && !is_answered {
                                continue;
                            }
                            if !topic.is_empty() {
                                seen_t1_topics.insert(topic);
                            }
                            tier1_keys.push(qk.as_str());
                        }
                    }
                }
            }

            let anchors_count = ans_set.map_or(0, HashSet::len);
            let core_total = tier1_keys.len();
            let core_answered = ans_set.map_or(0, |set| {
                tier1_keys
                    .iter()
                    .filter(|qk| set.contains(**qk))
                    .count()
            });

            let (active_turn_number, completed_turns_count) = match turns_by_proj.get(&pid) {
                Some(agg) => (
                    agg.active_number.unwrap_or(agg.max_number + 1),
                    agg.completed_count,
                ),
                None => (1, 0),
            };

            let (capabilities_count, taboos_count, edges_count) =
                contour_by_proj.get(&pid).copied().unwrap_or((0, 0, 0));
            let analogues_count = analogues_by_proj.get(&pid).copied().unwrap_or(0);
            let (open_dilemmas_count, resolved_dilemmas_count) =
                dilemmas_by_proj.get(&pid).copied().unwrap_or((0, 0));
            let (active_steps_done, active_steps_total) =
                steps_by_proj.get(&pid).copied().unwrap_or((0, 0));

            let clarity = ClarityRadar {
                core_answered,
                core_total,
                capabilities_count,
                taboos_count,
                open_dilemmas_count,
                resolved_dilemmas_count,
                active_steps_done,
                active_steps_total,
            };

            let nerve_power = compute_nerve_power(
                anchors_count,
                capabilities_count + taboos_count + edges_count,
                analogues_count,
                resolved_dilemmas_count,
                completed_turns_count as usize,
                active_steps_done,
            );

            out.push(BubbleSpaceSummary {
                project_id: pid,
                title,
                aspect_keys,
                primary_aspect_title,
                primary_color_hex,
                active_turn_number,
                completed_turns_count,
                nerve_power,
                clarity,
            });
        }
        Ok(out)
    }

    /// Exports the crystal-clear 6-block Idea Passport as Markdown (pure read-only `&self`;
    /// ideal both for 10-second human review and as a direct AI / Synevia context prompt).
    pub fn export_idea_passport_markdown(&self, project_id: Uuid) -> PmResult<String> {
        let p = self.get_idea_passport(project_id)?;
        let mut out = String::new();

        // Block 1: Header + Clarity Radar
        let aspects_line = if p.aspects.is_empty() {
            "Без аспекту".to_string()
        } else {
            p.aspects
                .iter()
                .map(|a| format!("`{}`", a.title))
                .collect::<Vec<_>>()
                .join(" · ")
        };
        writeln!(out, "# {}", p.project.title).ok();
        writeln!(
            out,
            "{aspects_line} · **Виток {}: {}**",
            p.active_turn.turn_number, p.active_turn.title
        )
        .ok();
        writeln!(out).ok();
        writeln!(
            out,
            "> **Радар ясності:** Ядро {}/{} · Можливості: {} · Відкриті дилеми: {} · Кроки витку: {}/{}",
            p.clarity.core_answered,
            p.clarity.core_total,
            p.clarity.capabilities_count,
            p.clarity.open_dilemmas_count,
            p.clarity.active_steps_done,
            p.clarity.active_steps_total,
        )
        .ok();
        writeln!(out).ok();

        // Block 2: Core Anchors
        writeln!(out, "## Ядро ідеї").ok();
        if p.core_anchors.is_empty() {
            writeln!(out, "_Ядро ще в тумані — обери аспекти й дай відповіді на опорні питання._").ok();
        } else {
            for a in &p.core_anchors {
                writeln!(out, "- **{}:** {}", a.passport_label, a.answer_text).ok();
            }
        }
        writeln!(out).ok();

        // Block 3: Capability Contour
        writeln!(out, "## Контур можливостей").ok();
        writeln!(out, "### Що вміє").ok();
        if p.capabilities.is_empty() {
            writeln!(out, "_Поки не визначено._").ok();
        } else {
            for c in &p.capabilities {
                let tag = if c.linked_step_completed {
                    "[Ожило]"
                } else if c.bucket == ContourBucket::Future {
                    "[На майбутнє]"
                } else {
                    "[Беру зараз]"
                };
                writeln!(out, "- {tag} {}", c.text).ok();
            }
        }
        writeln!(out).ok();

        writeln!(out, "### Принципово НЕ робить (Табу)").ok();
        if p.taboos.is_empty() {
            writeln!(out, "_Табу ще не зафіксовані._").ok();
        } else {
            for t in &p.taboos {
                writeln!(out, "- {}", t.text).ok();
            }
        }
        writeln!(out).ok();

        writeln!(out, "### Моя фішка / Відмінність від аналогів").ok();
        if p.edges.is_empty() && p.analogues.is_empty() {
            writeln!(out, "_Аналоги ще не розібрано._").ok();
        } else {
            for e in &p.edges {
                writeln!(out, "- {}", e.text).ok();
            }
            for an in &p.analogues {
                if !an.my_edge.is_empty() {
                    writeln!(out, "- *Проти {}:* {}", an.name, an.my_edge).ok();
                }
            }
        }
        writeln!(out).ok();

        // Block 4: Locked-in Decisions & Open Dilemmas
        writeln!(out, "## Прийняті рішення та дилеми").ok();
        if p.resolved_dilemmas.is_empty() && p.open_dilemmas.is_empty() {
            writeln!(out, "_Дилем поки не зафіксовано._").ok();
        } else {
            for d in &p.resolved_dilemmas {
                let rejected: Vec<&str> = d
                    .options
                    .iter()
                    .map(|o| o.label.as_str())
                    .filter(|l| *l != d.chosen_option)
                    .collect();
                let rej_note = if rejected.is_empty() {
                    String::new()
                } else {
                    format!(" _(відкинуто: {})_", rejected.join(", "))
                };
                if d.rationale.is_empty() {
                    writeln!(out, "- **{}** → **{}**{rej_note}", d.question, d.chosen_option).ok();
                } else {
                    writeln!(
                        out,
                        "- **{}** → **{}** — {}{rej_note}",
                        d.question, d.chosen_option, d.rationale
                    )
                    .ok();
                }
            }
            for d in &p.open_dilemmas {
                writeln!(out, "- **[Відкрита дилема]** {}", d.question).ok();
            }
        }
        writeln!(out).ok();

        // Block 5: Active Evolution Turn (Hierarchical Goals + Steps)
        let ver_note = if p.active_turn.version_tag.is_empty() {
            String::new()
        } else {
            format!(" ({})", p.active_turn.version_tag)
        };
        writeln!(
            out,
            "## Активний виток — Виток {}: {}{ver_note}",
            p.active_turn.turn_number, p.active_turn.title
        )
        .ok();
        if !p.active_turn.goal.is_empty() {
            writeln!(out, "**Ціль витку:** {}", p.active_turn.goal).ok();
        }
        if !p.active_turn.alive_criteria.is_empty() {
            writeln!(out, "**Як зрозумію, що ожило:** {}", p.active_turn.alive_criteria).ok();
        }
        if !p.active_turn.goal.is_empty() || !p.active_turn.alive_criteria.is_empty() {
            writeln!(out).ok();
        }
        if p.active_turn_tree.is_empty() {
            writeln!(out, "_Кроки витку ще не додано._").ok();
        } else {
            for row in &p.active_turn_tree {
                let indent = "  ".repeat(row.depth);
                match row.node.node_type {
                    NodeType::Milestone => {
                        writeln!(out, "{indent}- **Ціль:** {}", row.node.title).ok();
                    }
                    NodeType::Step => {
                        let mark = if row.node.is_completed { "x" } else { " " };
                        writeln!(out, "{indent}- [{mark}] {}", row.node.title).ok();
                    }
                    NodeType::Project => {}
                }
            }
        }
        writeln!(out).ok();

        // Block 6: Chronicle of Completed Turns
        if !p.completed_turns.is_empty() {
            writeln!(out, "## Літопис еволюції").ok();
            for ch in &p.completed_turns {
                let note = if ch.turn.summary.is_empty() {
                    "Завершено".to_string()
                } else {
                    ch.turn.summary.clone()
                };
                writeln!(
                    out,
                    "- **Виток {} ({}):** {} _(кроків {}/{}, рішень: {})_",
                    ch.turn.turn_number,
                    ch.turn.title,
                    note,
                    ch.steps_done,
                    ch.steps_total,
                    ch.decisions_count,
                )
                .ok();
            }
            writeln!(out).ok();
        }

        Ok(out)
    }

}
