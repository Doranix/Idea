use std::collections::{HashMap, HashSet};

use chrono::Utc;
use rusqlite::{OptionalExtension, params};
use uuid::Uuid;

use crate::catalog::{ChallengeCard, ExperienceBricks, collect_bricks_for_aspects, scope_label_uk};
use crate::error::{PmError, PmResult};
use crate::evolution::{
    AspectDefinition, AspectQuestion, IdeaAnswer, PoolQuestionItem,
    reindex_project_evolution_fts_in,
};
use crate::manager::{ProjectManager, parse_dt, parse_uuid};

impl ProjectManager {
    // --- Aspect Library (editable in SQLite) ---

    pub fn list_aspects(&self) -> PmResult<Vec<AspectDefinition>> {
        let mut stmt = self.conn.prepare(
            "SELECT key, title, hint, anchor_example, color_hex, is_builtin, sort_order
             FROM aspect_definitions
             ORDER BY sort_order ASC, title ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(AspectDefinition {
                key: row.get(0)?,
                title: row.get(1)?,
                hint: row.get(2)?,
                anchor_example: row.get(3)?,
                color_hex: row.get(4)?,
                is_builtin: row.get::<_, i64>(5)? != 0,
                sort_order: row.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Creates or updates an aspect in the local SQLite library.
    pub fn upsert_aspect(
        &mut self,
        key: Option<&str>,
        title: &str,
        hint: &str,
        anchor_example: &str,
        color_hex: &str,
    ) -> PmResult<AspectDefinition> {
        let title = title.trim();
        if title.is_empty() {
            return Err(PmError::Validation("Назва аспекту не може бути порожньою".into()));
        }
        let clean_key = match key.map(str::trim).filter(|k| !k.is_empty()) {
            Some(k) => k.to_string(),
            None => format!("custom_{}", Uuid::now_v7().simple()),
        };
        let color = if color_hex.trim().starts_with('#') && color_hex.trim().len() == 7 {
            color_hex.trim().to_string()
        } else {
            "#D8B168".to_string()
        };
        let now_str = Utc::now().to_rfc3339();
        let existing_builtin: Option<(i64, i32)> = self
            .conn
            .query_row(
                "SELECT is_builtin, sort_order FROM aspect_definitions WHERE key = ?1",
                [&clean_key],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;

        let (is_builtin, sort_order) = match existing_builtin {
            Some((b, ord)) => (b != 0, ord),
            None => {
                let max_ord: i32 = self.conn.query_row(
                    "SELECT COALESCE(MAX(sort_order), 70) FROM aspect_definitions",
                    [],
                    |row| row.get(0),
                )?;
                (false, max_ord + 10)
            }
        };

        self.conn.execute(
            "INSERT INTO aspect_definitions
                (key, title, hint, anchor_example, color_hex, is_builtin, sort_order, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(key) DO UPDATE SET
                title = excluded.title,
                hint = excluded.hint,
                anchor_example = excluded.anchor_example,
                color_hex = excluded.color_hex",
            params![
                clean_key,
                title,
                hint.trim(),
                anchor_example.trim(),
                color,
                i64::from(is_builtin),
                sort_order,
                now_str,
            ],
        )?;

        Ok(AspectDefinition {
            key: clean_key,
            title: title.to_string(),
            hint: hint.trim().to_string(),
            anchor_example: anchor_example.trim().to_string(),
            color_hex: color,
            is_builtin,
            sort_order,
        })
    }

    pub fn delete_custom_aspect(&mut self, key: &str) -> PmResult<()> {
        let is_builtin: Option<i64> = self
            .conn
            .query_row(
                "SELECT is_builtin FROM aspect_definitions WHERE key = ?1",
                [key],
                |row| row.get(0),
            )
            .optional()?;
        match is_builtin {
            None => return Err(PmError::Validation("Аспект не знайдено".into())),
            Some(1) => {
                return Err(PmError::Validation(
                    "Вбудований аспект не можна видалити, але його можна відредагувати".into(),
                ));
            }
            Some(_) => {}
        }
        self.conn
            .execute("DELETE FROM aspect_definitions WHERE key = ?1", [key])?;
        Ok(())
    }

    pub fn list_aspect_questions(&self, aspect_key: &str) -> PmResult<Vec<AspectQuestion>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, aspect_key, question_key, passport_label, prompt, placeholder,
                    tier, sort_order, topic_group, followup_prompt, min_words, question_scope
             FROM aspect_questions
             WHERE aspect_key = ?1
             ORDER BY tier ASC, sort_order ASC, id ASC",
        )?;
        let rows = stmt.query_map([aspect_key], |row| {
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
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn upsert_aspect_question(
        &mut self,
        aspect_key: &str,
        question_key: Option<&str>,
        passport_label: &str,
        prompt: &str,
        placeholder: &str,
        tier: u8,
    ) -> PmResult<AspectQuestion> {
        let label = passport_label.trim();
        let prompt = prompt.trim();
        if label.is_empty() || prompt.is_empty() {
            return Err(PmError::Validation(
                "Заголовок для Паспорта та текст питання не можуть бути порожніми".into(),
            ));
        }
        let tier = tier.clamp(1, 2);
        let q_key = match question_key.map(str::trim).filter(|s| !s.is_empty()) {
            Some(k) => k.to_string(),
            None => format!("{aspect_key}.q_{}", Uuid::now_v7().simple()),
        };

        let existing_ord: Option<i32> = self
            .conn
            .query_row(
                "SELECT sort_order FROM aspect_questions WHERE question_key = ?1",
                [&q_key],
                |row| row.get(0),
            )
            .optional()?;
        let sort_order = match existing_ord {
            Some(o) => o,
            None => {
                let max_o: i32 = self.conn.query_row(
                    "SELECT COALESCE(MAX(sort_order), 0) FROM aspect_questions WHERE aspect_key = ?1",
                    [aspect_key],
                    |row| row.get(0),
                )?;
                max_o + 10
            }
        };

        self.conn.execute(
            "INSERT INTO aspect_questions
                (id, aspect_key, question_key, passport_label, prompt, placeholder,
                 tier, sort_order, topic_group, followup_prompt, min_words, question_scope)
             VALUES (?1, ?2, ?1, ?3, ?4, ?5, ?6, ?7, '', '', 6, 'idea')
             ON CONFLICT(question_key) DO UPDATE SET
                passport_label = excluded.passport_label,
                prompt = excluded.prompt,
                placeholder = excluded.placeholder,
                tier = excluded.tier",
            params![
                q_key,
                aspect_key,
                label,
                prompt,
                placeholder.trim(),
                i64::from(tier),
                sort_order,
            ],
        )?;

        Ok(AspectQuestion {
            id: q_key.clone(),
            aspect_key: aspect_key.to_string(),
            question_key: q_key,
            passport_label: label.to_string(),
            prompt: prompt.to_string(),
            placeholder: placeholder.trim().to_string(),
            tier,
            sort_order,
            topic_group: String::new(),
            followup_prompt: String::new(),
            min_words: 6,
            question_scope: "idea".to_string(),
        })
    }

    pub fn delete_aspect_question(&mut self, question_key: &str) -> PmResult<()> {
        self.conn.execute(
            "DELETE FROM aspect_questions WHERE question_key = ?1",
            [question_key],
        )?;
        Ok(())
    }

    // --- Project Aspects (1..3 composed roles) ---

    pub fn get_project_aspects(&self, project_id: Uuid) -> PmResult<Vec<AspectDefinition>> {
        let mut stmt = self.conn.prepare(
            "SELECT a.key, a.title, a.hint, a.anchor_example, a.color_hex, a.is_builtin, a.sort_order
             FROM project_aspects pa
             JOIN aspect_definitions a ON a.key = pa.aspect_key
             WHERE pa.project_id = ?1
             ORDER BY pa.position ASC, pa.created_at ASC",
        )?;
        let rows = stmt.query_map([project_id.to_string()], |row| {
            Ok(AspectDefinition {
                key: row.get(0)?,
                title: row.get(1)?,
                hint: row.get(2)?,
                anchor_example: row.get(3)?,
                color_hex: row.get(4)?,
                is_builtin: row.get::<_, i64>(5)? != 0,
                sort_order: row.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Sets up to 3 composed aspects for an idea (order preserved: index 0 = primary nerve color).
    /// Existing answers in `idea_answers` are NEVER deleted when aspects change.
    pub fn set_project_aspects(
        &mut self,
        project_id: Uuid,
        aspect_keys: &[String],
    ) -> PmResult<Vec<AspectDefinition>> {
        let mut unique_keys = Vec::new();
        let mut seen = HashSet::new();
        for k in aspect_keys {
            let trimmed = k.trim();
            if !trimmed.is_empty() && seen.insert(trimmed.to_string()) {
                unique_keys.push(trimmed.to_string());
            }
        }
        if unique_keys.len() > 3 {
            return Err(PmError::Validation(
                "Можна поєднати не більше 3 аспектів на одну ідею, щоб не розмити фокус".into(),
            ));
        }

        let now_str = Utc::now().to_rfc3339();
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "DELETE FROM project_aspects WHERE project_id = ?1",
            [project_id.to_string()],
        )?;
        for (idx, k) in unique_keys.iter().enumerate() {
            let exists: i64 = tx.query_row(
                "SELECT COUNT(*) FROM aspect_definitions WHERE key = ?1",
                [k],
                |row| row.get(0),
            )?;
            if exists == 0 {
                return Err(PmError::Validation(format!("Невідомий аспект: {k}")));
            }
            tx.execute(
                "INSERT INTO project_aspects (project_id, aspect_key, position, created_at)
                 VALUES (?1, ?2, ?3, ?4)",
                params![project_id.to_string(), k, idx as i64, now_str],
            )?;
        }
        tx.commit()?;

        self.get_project_aspects(project_id)
    }

    /// Toggles an aspect on/off for an idea (respecting the max-3 composition cap).
    pub fn toggle_project_aspect(
        &mut self,
        project_id: Uuid,
        aspect_key: &str,
    ) -> PmResult<Vec<AspectDefinition>> {
        let current = self.get_project_aspects(project_id)?;
        let mut keys: Vec<String> = current.into_iter().map(|a| a.key).collect();
        if let Some(pos) = keys.iter().position(|k| k == aspect_key) {
            keys.remove(pos);
        } else {
            if keys.len() >= 3 {
                return Err(PmError::Validation(
                    "Уже обрано 3 аспекти — зніми один, перш ніж додати інший".into(),
                ));
            }
            keys.push(aspect_key.to_string());
        }
        self.set_project_aspects(project_id, &keys)
    }

    /// Promotes an attached aspect to position 0 (sets bubble nerve color & Wave-1 priority)
    /// without detaching other aspects.
    pub fn set_primary_project_aspect(
        &mut self,
        project_id: Uuid,
        aspect_key: &str,
    ) -> PmResult<Vec<AspectDefinition>> {
        let current = self.get_project_aspects(project_id)?;
        let mut keys: Vec<String> = current.into_iter().map(|a| a.key).collect();
        if let Some(pos) = keys.iter().position(|k| k == aspect_key) {
            let promoted = keys.remove(pos);
            keys.insert(0, promoted);
            self.set_project_aspects(project_id, &keys)
        } else {
            self.get_project_aspects(project_id)
        }
    }

    // --- Universal Question Pool & Answers (survives aspect switches & ready for Synevia) ---

    pub fn list_idea_answers(&self, project_id: Uuid) -> PmResult<Vec<IdeaAnswer>> {
        let mut stmt = self.conn.prepare(
            "SELECT project_id, question_key, aspect_key, passport_label, question_prompt, answer_text, updated_at
             FROM idea_answers
             WHERE project_id = ?1
             ORDER BY updated_at ASC",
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
            ))
        })?;
        let mut out = Vec::new();
        for r in rows {
            let (pid, qk, ak, label, prompt, text, upd) = r?;
            out.push(IdeaAnswer {
                project_id: parse_uuid(&pid)?,
                question_key: qk,
                aspect_key: ak,
                passport_label: label,
                question_prompt: prompt,
                answer_text: text,
                updated_at: parse_dt(&upd)?,
            });
        }
        Ok(out)
    }

    /// Saves an answer for any question (from an aspect pool, custom, or future AI/Synevia)
    /// inside a single atomic SQLite transaction (answer UPSERT/DELETE + FTS5 reindex).
    pub fn save_idea_answer(
        &mut self,
        project_id: Uuid,
        question_key: &str,
        aspect_key: &str,
        passport_label: &str,
        question_prompt: &str,
        answer_text: &str,
    ) -> PmResult<IdeaAnswer> {
        let qk = question_key.trim();
        if qk.is_empty() {
            return Err(PmError::Validation("Ключ питання не може бути порожнім".into()));
        }
        let now = Utc::now();
        let now_str = now.to_rfc3339();
        let cleaned = answer_text.trim().to_string();

        let tx = self.conn.unchecked_transaction()?;
        if cleaned.is_empty() {
            tx.execute(
                "DELETE FROM idea_answers WHERE project_id = ?1 AND question_key = ?2",
                params![project_id.to_string(), qk],
            )?;
        } else {
            tx.execute(
                "INSERT INTO idea_answers
                    (project_id, question_key, aspect_key, passport_label, question_prompt, answer_text, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(project_id, question_key) DO UPDATE SET
                    aspect_key = excluded.aspect_key,
                    passport_label = excluded.passport_label,
                    question_prompt = excluded.question_prompt,
                    answer_text = excluded.answer_text,
                    updated_at = excluded.updated_at",
                params![
                    project_id.to_string(),
                    qk,
                    aspect_key.trim(),
                    passport_label.trim(),
                    question_prompt.trim(),
                    cleaned,
                    now_str,
                ],
            )?;
        }

        reindex_project_evolution_fts_in(&tx, project_id)?;
        tx.commit()?;

        Ok(IdeaAnswer {
            project_id,
            question_key: qk.to_string(),
            aspect_key: aspect_key.trim().to_string(),
            passport_label: passport_label.trim().to_string(),
            question_prompt: question_prompt.trim().to_string(),
            answer_text: cleaned,
            updated_at: now,
        })
    }

    /// Composes the unified, topic-deduplicated question pool from the idea's 1..3 aspects,
    /// plus any answered Challenge Cards and preserved history answers.
    ///
    /// Deduplication rule: Wave 1 (Tier 1) never asks two overlapping `topic_group` questions
    /// across hybrid aspects — secondary duplicates smoothly shift to Wave 2 (Tier 2).
    pub fn get_project_question_pool(&self, project_id: Uuid) -> PmResult<Vec<PoolQuestionItem>> {
        let aspects = self.get_project_aspects(project_id)?;
        let answers = self.list_idea_answers(project_id)?;
        let answer_map: HashMap<String, IdeaAnswer> = answers
            .iter()
            .cloned()
            .map(|a| (a.question_key.clone(), a))
            .collect();

        let mut seen_keys: HashSet<String> = HashSet::new();
        let mut seen_tier1_topics: HashSet<String> = HashSet::new();
        let mut tier1_items: Vec<PoolQuestionItem> = Vec::new();
        let mut tier2_items: Vec<PoolQuestionItem> = Vec::new();

        for aspect in &aspects {
            let qs = self.list_aspect_questions(&aspect.key)?;
            for q in qs {
                if !seen_keys.insert(q.question_key.clone()) {
                    continue;
                }
                let answer_text = answer_map
                    .get(&q.question_key)
                    .map(|a| a.answer_text.clone())
                    .unwrap_or_default();
                let is_answered = !answer_text.trim().is_empty();

                let effective_tier = if q.tier == 1 {
                    let topic = q.topic_group.trim();
                    if !topic.is_empty() && seen_tier1_topics.contains(topic) && !is_answered {
                        2
                    } else {
                        if !topic.is_empty() {
                            seen_tier1_topics.insert(topic.to_string());
                        }
                        1
                    }
                } else {
                    2
                };

                let item = PoolQuestionItem {
                    question_key: q.question_key,
                    aspect_key: aspect.key.clone(),
                    aspect_title: aspect.title.clone(),
                    aspect_color_hex: aspect.color_hex.clone(),
                    passport_label: q.passport_label,
                    prompt: q.prompt,
                    placeholder: q.placeholder,
                    tier: effective_tier,
                    topic_group: q.topic_group,
                    followup_prompt: q.followup_prompt,
                    min_words: q.min_words,
                    question_scope: q.question_scope,
                    answer_text,
                    is_preserved_history: false,
                };
                if effective_tier == 1 {
                    tier1_items.push(item);
                } else {
                    tier2_items.push(item);
                }
            }
        }

        let mut pool = Vec::with_capacity(tier1_items.len() + tier2_items.len());
        pool.extend(tier1_items);
        pool.extend(tier2_items);

        // Hydrate answered Challenge Cards & preserved answers from removed aspects
        let cards_by_key: HashMap<String, ChallengeCard> = self
            .list_challenge_cards(project_id)
            .unwrap_or_default()
            .into_iter()
            .map(|c| (c.card_key.clone(), c))
            .collect();
        let aspect_lookup: HashMap<String, AspectDefinition> = self
            .list_aspects()?
            .into_iter()
            .map(|a| (a.key.clone(), a))
            .collect();

        for ans in answers {
            if ans.answer_text.trim().is_empty() || seen_keys.contains(&ans.question_key) {
                continue;
            }
            if let Some(card) = cards_by_key.get(&ans.question_key) {
                pool.push(PoolQuestionItem {
                    question_key: card.card_key.clone(),
                    aspect_key: card.scope.clone(),
                    aspect_title: card.scope_title.clone(),
                    aspect_color_hex: "#E5A24C".to_string(),
                    passport_label: card.passport_label.clone(),
                    prompt: card.prompt.clone(),
                    placeholder: card.placeholder.clone(),
                    tier: 3,
                    topic_group: card.scope.clone(),
                    followup_prompt: card.followup_prompt.clone(),
                    min_words: 5,
                    question_scope: card.scope.clone(),
                    answer_text: ans.answer_text,
                    is_preserved_history: false,
                });
                continue;
            }
            let (title, color) = aspect_lookup
                .get(&ans.aspect_key)
                .map(|a| (a.title.clone(), a.color_hex.clone()))
                .unwrap_or_else(|| ("Збережене".to_string(), "#9496A6".to_string()));
            pool.push(PoolQuestionItem {
                question_key: ans.question_key,
                aspect_key: ans.aspect_key,
                aspect_title: title,
                aspect_color_hex: color,
                passport_label: if ans.passport_label.is_empty() {
                    "Опора".to_string()
                } else {
                    ans.passport_label
                },
                prompt: if ans.question_prompt.is_empty() {
                    "Збережена відповідь".to_string()
                } else {
                    ans.question_prompt
                },
                placeholder: String::new(),
                tier: 2,
                topic_group: String::new(),
                followup_prompt: String::new(),
                min_words: 6,
                question_scope: "idea".to_string(),
                answer_text: ans.answer_text,
                is_preserved_history: true,
            });
        }

        Ok(pool)
    }

    /// Lists all 12 cross-aspect Challenge Cards (`stress` / `turn` / `tech`) with current answers
    /// for `project_id` (pure read-only `&self`).
    pub fn list_challenge_cards(&self, project_id: Uuid) -> PmResult<Vec<ChallengeCard>> {
        let answers: HashMap<String, String> = self
            .list_idea_answers(project_id)?
            .into_iter()
            .map(|a| (a.question_key, a.answer_text))
            .collect();

        let mut stmt = self.conn.prepare(
            "SELECT card_key, scope, passport_label, prompt, placeholder, followup_prompt, sort_order
             FROM challenge_cards
             ORDER BY sort_order ASC, card_key ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let card_key: String = row.get(0)?;
            let scope: String = row.get(1)?;
            Ok(ChallengeCard {
                scope_title: scope_label_uk(&scope).to_string(),
                answer_text: answers.get(&card_key).cloned().unwrap_or_default(),
                card_key,
                scope,
                passport_label: row.get(2)?,
                prompt: row.get(3)?,
                placeholder: row.get(4)?,
                followup_prompt: row.get(5)?,
                sort_order: row.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    /// Draws the next unanswered Challenge Card on demand (optionally filtered by scope:
    /// `"stress"`, `"turn"`, or `"tech"`). Pure read-only (`&self`).
    pub fn draw_next_challenge_card(
        &self,
        project_id: Uuid,
        scope_filter: Option<&str>,
    ) -> PmResult<Option<ChallengeCard>> {
        let cards = self.list_challenge_cards(project_id)?;
        Ok(cards.into_iter().find(|c| {
            c.answer_text.trim().is_empty()
                && scope_filter.is_none_or(|wanted| c.scope == wanted)
        }))
    }

    /// Returns «Цеглинки досвіду» (LEGO starter bricks) tailored to `project_id`'s aspects,
    /// automatically filtering out capabilities, taboos, dilemmas & steps already present!
    pub fn list_experience_bricks(&self, project_id: Uuid) -> PmResult<ExperienceBricks> {
        let aspect_keys: Vec<String> = self
            .get_project_aspects(project_id)?
            .into_iter()
            .map(|a| a.key)
            .collect();
        let mut bricks = collect_bricks_for_aspects(&aspect_keys);

        let existing_contour: HashSet<String> = self
            .list_contour_items(project_id)?
            .into_iter()
            .map(|c| c.text.trim().to_lowercase())
            .collect();
        let existing_dilemmas: HashSet<String> = self
            .list_dilemmas(project_id)?
            .into_iter()
            .map(|d| d.question.trim().to_lowercase())
            .collect();
        let active_turn = self.get_active_turn(project_id)?;
        let existing_steps: HashSet<String> = self
            .list_turn_steps(project_id, &active_turn)?
            .into_iter()
            .map(|s| s.title.trim().to_lowercase())
            .collect();

        bricks
            .capabilities
            .retain(|c| !existing_contour.contains(&c.to_lowercase()));
        bricks
            .taboos
            .retain(|t| !existing_contour.contains(&t.to_lowercase()));
        bricks
            .dilemmas
            .retain(|d| !existing_dilemmas.contains(&d.question.to_lowercase()));
        bricks
            .steps
            .retain(|s| !existing_steps.contains(&s.to_lowercase()));

        Ok(bricks)
    }

}
