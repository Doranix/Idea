use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use iced::keyboard;
use iced::widget::{Id, canvas, text_editor};
use iced::{Subscription, Task, Theme, window};
use pm_core::{
    AspectDefinition, AspectQuestion, BubbleSpaceSummary, ChallengeCard, DeleteImpact,
    ExperienceBricks, IdeaPassportView, PoolQuestionItem, ProfileInfo, ProfileRegistry,
    ProjectManager, TurnReleasePreview, compute_clarity_ratio, next_recommended_question,
};
use uuid::Uuid;

use crate::config::UiConfig;
use crate::design::theme::CodexPalette;
use crate::i18n::{Tr, tr};
use crate::layout_store::SpaceLayout;
use crate::message::Message;
use crate::space::{BubbleMeta, BubbleSpacePhysics};

/// Debounce delay before persisting typed Focus Dialog answers to SQLite + FTS5.
pub const ANSWER_DEBOUNCE_MS: u64 = 400;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BubbleSection {
    Fog,
    Analogues,
    Dilemmas,
    TurnSteps,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone)]
pub enum Modal {
    RenameIdea,
    SafeDelete {
        impact: DeleteImpact,
        node_title: String,
    },
    CreateDilemma,
    ResolveDilemma {
        dilemma_id: Uuid,
        chosen_option_id: String,
        chosen_option_label: String,
    },
    StuckHelper,
    CompleteTurn {
        preview: TurnReleasePreview,
    },
    AspectLibrary,
    Profiles,
    Settings,
}

pub struct App {
    // Core handles
    pub registry: ProfileRegistry,
    pub pm: Option<ProjectManager>,
    pub active_profile_id: Option<Uuid>,
    pub active_profile_name: String,
    pub active_db_path: String,

    // Visual & Physics Space
    pub ui_config: UiConfig,
    pub palette: CodexPalette,
    pub bg_cache: canvas::Cache,
    pub grid_cache: canvas::Cache,
    pub physics: BubbleSpacePhysics,
    pub last_titlebar_click: Option<Instant>,
    pub spark_input_id: Id,
    pub search_input_id: Id,

    // Space overlays & aspect library cache
    pub all_aspects: Vec<AspectDefinition>,
    pub bubble_aspect_keys: HashMap<Uuid, Vec<String>>,
    pub aspect_filter: Option<String>,
    pub spark_input: String,
    pub menu_open: bool,
    pub search_open: bool,
    pub search_query: String,
    pub active_modal: Option<Modal>,
    pub toast: Option<(String, ToastKind, Instant)>,
    pub profiles: Vec<ProfileInfo>,

    // Opened Bubble (Combo 1+2: Quiet Focus Dialog Left + Live 6-Block Passport Right)
    pub open_bubble_id: Option<Uuid>,
    pub bubble_section: BubbleSection,
    pub show_aspect_picker: bool,
    pub chronicle_expanded: bool,

    pub detail_passport: Option<IdeaPassportView>,
    pub detail_pool: Vec<PoolQuestionItem>,
    pub detail_cards: Vec<ChallengeCard>,
    pub detail_bricks: ExperienceBricks,
    pub show_bricks: bool,
    pub answer_drafts: HashMap<String, String>,
    pub focused_question_key: Option<String>,
    pub focus_editor: text_editor::Content,
    /// Pending debounced write: `(project_id, question_key, last_edited_at)`.
    pub pending_answer_save: Option<(Uuid, String, Instant)>,

    // Turn & solo-companion drafts
    pub turn_title_draft: String,
    pub turn_goal_draft: String,
    pub resume_note_draft: String,
    pub new_step_draft: String,
    pub new_milestone_draft: String,
    pub adding_substep_for: Option<Uuid>,
    pub substep_draft: String,
    pub complete_turn_version: String,
    pub complete_turn_summary: String,
    pub complete_turn_carry_over: bool,
    pub next_turn_title: String,
    pub next_turn_goal: String,

    // «Я застряг» anti-stuck drafts
    pub stuck_step_id: Option<Uuid>,
    pub stuck_micro_1: String,
    pub stuck_micro_2: String,
    pub stuck_micro_3: String,

    // Analogue & Contour drafts
    pub analogue_name: String,
    pub analogue_take: String,
    pub analogue_reject: String,
    pub analogue_edge: String,
    pub capability_draft: String,
    pub taboo_draft: String,
    pub edge_draft: String,

    // Dilemma drafts
    pub dilemma_question: String,
    pub dilemma_opt_a: (String, String, String),
    pub dilemma_opt_b: (String, String, String),
    pub dilemma_opt_c: (String, String, String),
    pub resolve_rationale: String,

    // Aspect Library modal drafts
    pub lib_selected_key: Option<String>,
    pub lib_questions: Vec<AspectQuestion>,
    pub lib_aspect_title: String,
    pub lib_aspect_hint: String,
    pub lib_aspect_anchor: String,
    pub lib_aspect_color: String,
    pub lib_q_label: String,
    pub lib_q_prompt: String,
    pub lib_q_placeholder: String,
    pub lib_q_tier: u8,

    // Rename & Profile drafts
    pub rename_title: String,
    pub rename_desc: String,
    pub new_profile_name: String,
    pub attach_profile_name: String,
}

impl App {
    pub fn boot() -> (Self, Task<Message>) {
        let ui_config = UiConfig::load();
        let palette = CodexPalette::obsidian();

        let registry = ProfileRegistry::load_default()
            .expect("Не вдалося ініціалізувати реєстр профілів pm_core");
        let (active_id, active_name, active_db_path) = registry
            .active_profile()
            .map(|p| (Some(p.id), p.name.clone(), p.db_path.display().to_string()))
            .unwrap_or_else(|_| (None, "Основний".into(), String::new()));

        let (pm, init_toast) = match registry.open_active() {
            Ok(pm) => (Some(pm), None),
            Err(e) => (None, Some((e.to_string(), ToastKind::Error, Instant::now()))),
        };

        let mut app = Self {
            registry,
            pm,
            active_profile_id: active_id,
            active_profile_name: active_name,
            active_db_path,
            ui_config,
            palette,
            bg_cache: canvas::Cache::new(),
            grid_cache: canvas::Cache::new(),
            physics: BubbleSpacePhysics::new(),
            last_titlebar_click: None,
            spark_input_id: Id::new("idea_spark_input"),
            search_input_id: Id::new("idea_search_input"),
            all_aspects: Vec::new(),
            bubble_aspect_keys: HashMap::new(),
            aspect_filter: None,
            spark_input: String::new(),
            menu_open: false,
            search_open: false,
            search_query: String::new(),
            active_modal: None,
            toast: init_toast,
            profiles: Vec::new(),
            open_bubble_id: None,
            bubble_section: BubbleSection::Fog,
            show_aspect_picker: false,
            chronicle_expanded: false,
            detail_passport: None,
            detail_pool: Vec::new(),
            detail_cards: Vec::new(),
            detail_bricks: ExperienceBricks::default(),
            show_bricks: true,
            answer_drafts: HashMap::new(),
            focused_question_key: None,
            focus_editor: text_editor::Content::new(),
            pending_answer_save: None,
            turn_title_draft: String::new(),
            turn_goal_draft: String::new(),
            resume_note_draft: String::new(),
            new_step_draft: String::new(),
            new_milestone_draft: String::new(),
            adding_substep_for: None,
            substep_draft: String::new(),
            complete_turn_version: String::new(),
            complete_turn_summary: String::new(),
            complete_turn_carry_over: true,
            next_turn_title: String::new(),
            next_turn_goal: String::new(),
            stuck_step_id: None,
            stuck_micro_1: String::new(),
            stuck_micro_2: String::new(),
            stuck_micro_3: String::new(),
            analogue_name: String::new(),
            analogue_take: String::new(),
            analogue_reject: String::new(),
            analogue_edge: String::new(),
            capability_draft: String::new(),
            taboo_draft: String::new(),
            edge_draft: String::new(),
            dilemma_question: String::new(),
            dilemma_opt_a: (String::new(), String::new(), String::new()),
            dilemma_opt_b: (String::new(), String::new(), String::new()),
            dilemma_opt_c: (String::new(), String::new(), String::new()),
            resolve_rationale: String::new(),
            lib_selected_key: None,
            lib_questions: Vec::new(),
            lib_aspect_title: String::new(),
            lib_aspect_hint: String::new(),
            lib_aspect_anchor: String::new(),
            lib_aspect_color: "#D8B168".into(),
            lib_q_label: String::new(),
            lib_q_prompt: String::new(),
            lib_q_placeholder: String::new(),
            lib_q_tier: 1,
            rename_title: String::new(),
            rename_desc: String::new(),
            new_profile_name: String::new(),
            attach_profile_name: String::new(),
        };

        app.refresh_all();
        app.load_saved_layout();
        (app, Task::none())
    }

    pub fn load_saved_layout(&mut self) {
        if let Some(pid) = self.active_profile_id {
            let layout = SpaceLayout::load(pid);
            self.physics.apply_saved_layout(&layout);
            self.grid_cache.clear();
        }
    }

    pub fn save_current_layout(&self) {
        if let Some(pid) = self.active_profile_id {
            self.physics.export_layout().save(pid);
        }
    }

    pub fn tr(&self) -> &'static Tr {
        tr(self.ui_config.language)
    }

    pub fn title(&self) -> String {
        format!("{} — {}", self.tr().app_name, self.active_profile_name)
    }

    pub fn theme(&self) -> Theme {
        self.palette.to_iced_theme()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![keyboard::listen().map(Message::KeyboardEvent)];

        if self.open_bubble_id.is_none() && self.active_modal.is_none() {
            subs.push(window::frames().map(Message::FrameTick));
        } else if self.toast.is_some() || self.pending_answer_save.is_some() {
            subs.push(iced::time::every(Duration::from_millis(120)).map(Message::FrameTick));
        }

        Subscription::batch(subs)
    }

    pub fn show_toast(&mut self, msg: impl Into<String>, kind: ToastKind) {
        self.toast = Some((msg.into(), kind, Instant::now()));
    }

    /// Loads all ideas into the floating Space via batch-aggregated read-only SQL queries.
    pub fn refresh_all(&mut self) {
        self.profiles = self.registry.list_profiles();
        if let Ok(active) = self.registry.active_profile() {
            self.active_profile_id = Some(active.id);
            self.active_profile_name = active.name.clone();
            self.active_db_path = active.db_path.display().to_string();
        }

        let mut incoming = Vec::new();
        let mut new_aspect_keys: HashMap<Uuid, Vec<String>> = HashMap::new();
        let mut err_msg: Option<String> = None;

        if let Some(pm) = self.pm.as_ref() {
            if let Ok(aspects) = pm.list_aspects() {
                self.all_aspects = aspects;
            }

            let matching_search: Option<HashSet<Uuid>> = if !self.search_query.trim().is_empty() {
                pm.search_all(&self.search_query, 200)
                    .ok()
                    .map(|hits| hits.into_iter().filter_map(|h| h.project_id).collect())
            } else {
                None
            };

            match pm.list_bubble_summaries() {
                Ok(summaries) => {
                    let q_lower = self.search_query.trim().to_lowercase();
                    for s in summaries {
                        let search_ok = match &matching_search {
                            None => true,
                            Some(set) => {
                                set.contains(&s.project_id)
                                    || s.title.to_lowercase().contains(&q_lower)
                            }
                        };
                        let aspect_ok = match &self.aspect_filter {
                            None => true,
                            Some(key) => s.aspect_keys.iter().any(|k| k == key),
                        };

                        new_aspect_keys.insert(s.project_id, s.aspect_keys.clone());
                        incoming.push(bubble_meta_from_summary(
                            s,
                            search_ok && aspect_ok,
                            tr(self.ui_config.language),
                        ));
                    }
                }
                Err(e) => err_msg = Some(e.to_string()),
            }
        }

        if let Some(msg) = err_msg {
            self.show_toast(msg, ToastKind::Error);
        }

        self.bubble_aspect_keys = new_aspect_keys;
        self.physics.sync_from_items(incoming);

        if let Some(open_id) = self.open_bubble_id {
            self.load_bubble_details(open_id, false);
        }
    }

    /// Lightweight targeted filter update for Space search & aspect chips — zero full DB reload!
    pub fn apply_space_filters(&mut self) {
        let trimmed = self.search_query.trim();
        let matching_search: Option<HashSet<Uuid>> = if !trimmed.is_empty() {
            self.pm.as_ref().and_then(|pm| {
                pm.search_all(trimmed, 200)
                    .ok()
                    .map(|hits| hits.into_iter().filter_map(|h| h.project_id).collect())
            })
        } else {
            None
        };
        let q_lower = trimmed.to_lowercase();

        for b in &mut self.physics.bubbles {
            let search_ok = match &matching_search {
                None => true,
                Some(set) => set.contains(&b.id) || b.title.to_lowercase().contains(&q_lower),
            };
            let aspect_ok = match &self.aspect_filter {
                None => true,
                Some(key) => self
                    .bubble_aspect_keys
                    .get(&b.id)
                    .is_some_and(|keys| keys.iter().any(|k| k == key)),
            };
            b.matches_filter = search_ok && aspect_ok;
        }
    }

    pub fn load_bubble_details(&mut self, project_id: Uuid, reset_drafts: bool) {
        let Some(pm) = self.pm.as_ref() else {
            return;
        };
        let Ok(passport) = pm.get_idea_passport(project_id) else {
            self.open_bubble_id = None;
            self.detail_passport = None;
            return;
        };
        let pool = pm.get_project_question_pool(project_id).unwrap_or_default();
        let cards = pm.list_challenge_cards(project_id).unwrap_or_default();
        let bricks = pm.list_experience_bricks(project_id).unwrap_or_default();

        if reset_drafts {
            self.answer_drafts.clear();
            for q in &pool {
                self.answer_drafts
                    .insert(q.question_key.clone(), q.answer_text.clone());
            }
            self.turn_title_draft = passport.active_turn.title.clone();
            self.turn_goal_draft = passport.active_turn.goal.clone();
            self.resume_note_draft = passport.active_turn.resume_note.clone();
            self.adding_substep_for = None;
            self.substep_draft.clear();
            self.show_aspect_picker = passport.aspects.is_empty();
            self.chronicle_expanded = false;

            let initial_focus = next_recommended_question(&pool);
            self.set_focus_question_internal(initial_focus);
        } else {
            for q in &pool {
                self.answer_drafts
                    .entry(q.question_key.clone())
                    .or_insert_with(|| q.answer_text.clone());
            }
            // Ensure focused_question_key still points to a valid question in the pool
            let valid = self
                .focused_question_key
                .as_ref()
                .is_some_and(|k| pool.iter().any(|q| &q.question_key == k));
            if !valid {
                let fallback = next_recommended_question(&pool);
                self.set_focus_question_internal(fallback);
            }
            if self.turn_title_draft.is_empty() {
                self.turn_title_draft = passport.active_turn.title.clone();
            }
        }

        self.detail_passport = Some(passport);
        self.detail_pool = pool;
        self.detail_cards = cards;
        self.detail_bricks = bricks;
    }

    pub fn set_focus_question_internal(&mut self, key: Option<String>) {
        self.focused_question_key = key.clone();
        let text = key
            .as_ref()
            .and_then(|k| self.answer_drafts.get(k))
            .cloned()
            .unwrap_or_default();
        self.focus_editor = text_editor::Content::with_text(&text);
    }

    pub fn load_library_aspect(&mut self, key: &str) {
        if let Some(a) = self.all_aspects.iter().find(|a| a.key == key).cloned() {
            self.lib_selected_key = Some(a.key.clone());
            self.lib_aspect_title = a.title;
            self.lib_aspect_hint = a.hint;
            self.lib_aspect_anchor = a.anchor_example;
            self.lib_aspect_color = a.color_hex;
            if let Some(pm) = self.pm.as_ref() {
                self.lib_questions = pm.list_aspect_questions(&a.key).unwrap_or_default();
            }
        }
    }

    /// Updates in-memory draft immediately on keystroke and arms the 400 ms debounce timer
    /// (zero disk I/O while typing; Live Passport right column stays 100% real-time).
    pub fn mark_focused_answer_dirty(&mut self) {
        let Some(project_id) = self.open_bubble_id else {
            return;
        };
        let Some(q_key) = self.focused_question_key.clone() else {
            return;
        };
        let text = self.focus_editor.text();
        self.answer_drafts.insert(q_key.clone(), text);
        self.pending_answer_save = Some((project_id, q_key, Instant::now()));
    }

    /// Flushes any pending debounced answer to SQLite inside one atomic transaction and
    /// refreshes ONLY the edited bubble's passport & Space metadata (instant no-op if clean).
    pub fn flush_pending_answer_save(&mut self) {
        let Some((project_id, q_key, _)) = self.pending_answer_save.take() else {
            return;
        };
        let Some(q) = self
            .detail_pool
            .iter()
            .find(|item| item.question_key == q_key)
            .cloned()
        else {
            return;
        };
        let text = self
            .answer_drafts
            .get(&q_key)
            .cloned()
            .unwrap_or_else(|| self.focus_editor.text());

        if let Some(pm) = self.pm.as_mut()
            && pm
                .save_idea_answer(
                    project_id,
                    &q.question_key,
                    &q.aspect_key,
                    &q.passport_label,
                    &q.prompt,
                    &text,
                )
                .is_ok()
        {
            if let Ok(passport) = pm.get_idea_passport(project_id) {
                let primary = passport.aspects.first();
                let summary = BubbleSpaceSummary {
                    project_id,
                    title: passport.project.title.clone(),
                    aspect_keys: passport.aspects.iter().map(|a| a.key.clone()).collect(),
                    primary_aspect_title: primary.map(|a| a.title.clone()),
                    primary_color_hex: primary.map(|a| a.color_hex.clone()),
                    active_turn_number: passport.active_turn.turn_number,
                    completed_turns_count: passport.completed_turns.len() as u32,
                    nerve_power: passport.nerve_power,
                    clarity: passport.clarity,
                };
                let matches = self
                    .physics
                    .bubbles
                    .iter()
                    .find(|b| b.id == project_id)
                    .is_none_or(|b| b.matches_filter);
                self.physics.update_single_meta(bubble_meta_from_summary(
                    summary,
                    matches,
                    tr(self.ui_config.language),
                ));
                self.detail_passport = Some(passport);
            }
            if let Some(item) = self
                .detail_pool
                .iter_mut()
                .find(|i| i.question_key == q_key)
            {
                item.answer_text = text.trim().to_string();
            }
            if let Some(card) = self
                .detail_cards
                .iter_mut()
                .find(|c| c.card_key == q_key)
            {
                card.answer_text = text.trim().to_string();
            }
        }
    }
}

fn bubble_meta_from_summary(
    mut s: BubbleSpaceSummary,
    matches_filter: bool,
    t: &Tr,
) -> BubbleMeta {
    let clarity_ratio = compute_clarity_ratio(&s.clarity);
    let status_caption = t.bubble_caption(&s);
    let localized_aspect = s.aspect_keys.first().and_then(|k| {
        s.primary_aspect_title
            .as_deref()
            .map(|db_t| t.aspect_title(k, db_t).to_string())
    });
    if localized_aspect.is_some() {
        s.primary_aspect_title = localized_aspect;
    }
    BubbleMeta {
        id: s.project_id,
        title: s.title,
        primary_aspect_title: s.primary_aspect_title,
        primary_color_hex: s.primary_color_hex,
        active_turn_number: s.active_turn_number,
        completed_turns_count: s.completed_turns_count,
        nerve_power: s.nerve_power,
        clarity_ratio,
        open_dilemmas_count: s.clarity.open_dilemmas_count,
        status_caption,
        matches_filter,
    }
}
