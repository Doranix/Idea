use std::time::Instant;

use iced::{Color, Task, Vector};
use pm_core::PoolQuestionItem;

use crate::message::Message;
use crate::space::DOUBLE_CLICK_MS;
use crate::state::{App, BubbleSection, ToastKind};

impl App {
    pub(super) fn update_space(&mut self, message: Message) -> Task<Message> {
        match message {
            // --- Floating Space Canvas Physics, Camera Pan/Zoom & Pointer Interactions ---
            Message::SpaceResized(size) => {
                self.physics.viewport_size = size;
                self.bg_cache.clear();
                self.grid_cache.clear();
                Task::none()
            }
            Message::SpaceHoverChanged(id) => {
                self.physics.hovered_id = id;
                Task::none()
            }
            Message::SpaceZoom(screen_pt, delta_lines) => {
                self.physics.zoom_at(screen_pt, delta_lines);
                self.grid_cache.clear();
                Task::none()
            }
            Message::ResetCamera => {
                self.physics.reset_camera();
                self.grid_cache.clear();
                self.save_current_layout();
                Task::none()
            }
            Message::FitAllBubbles => {
                self.physics.fit_all_bubbles();
                self.grid_cache.clear();
                self.save_current_layout();
                Task::none()
            }
            Message::SetAspectFilter(key) => {
                self.aspect_filter = if self.aspect_filter == key { None } else { key };
                self.apply_space_filters();
                Task::none()
            }
            Message::SpaceLeftPress(screen_pt) => {
                self.menu_open = false;
                if let Some(hit_id) = self.physics.hit_test_screen(screen_pt) {
                    let world_pt = self.physics.screen_to_world(screen_pt);
                    if let Some(b) = self.physics.bubbles.iter().find(|b| b.id == hit_id) {
                        self.physics.dragging_id = Some(hit_id);
                        self.physics.drag_offset_world =
                            Vector::new(b.x - world_pt.x, b.y - world_pt.y);
                        self.physics.press_origin_screen = Some(screen_pt);
                        self.physics.drag_moved_dist = 0.0;
                    }
                    if let Some(idx) = self.physics.bubbles.iter().position(|b| b.id == hit_id) {
                        let body = self.physics.bubbles.remove(idx);
                        self.physics.bubbles.push(body);
                    }
                    Task::none()
                } else {
                    // Check double-click on empty space -> focus spark input & spawn at this world point!
                    let now = Instant::now();
                    let is_dbl = self.physics.last_empty_click.is_some_and(|(prev_pt, t)| {
                        now.duration_since(t) < DOUBLE_CLICK_MS
                            && (prev_pt.x - screen_pt.x).hypot(prev_pt.y - screen_pt.y) < 18.0
                    });
                    if is_dbl {
                        let world_pt = self.physics.screen_to_world(screen_pt);
                        self.physics.last_empty_click = None;
                        self.physics.next_spawn_world = Some(world_pt);
                        self.physics
                            .emit_ripple_world(world_pt, Color::from_rgb(0.61, 0.52, 0.91));
                        self.show_toast(
                            "Напиши ідею внизу і натисни Enter — вона з'явиться саме тут",
                            ToastKind::Success,
                        );
                        iced::widget::operation::focus(self.spark_input_id.clone())
                    } else {
                        // Left click on empty space does NOT pan the map (Right/Middle drag pans).
                        self.physics.last_empty_click = Some((screen_pt, now));
                        Task::none()
                    }
                }
            }
            Message::SpacePanPress(screen_pt) => {
                self.menu_open = false;
                self.physics.is_panning = true;
                self.physics.pan_start_screen = screen_pt;
                self.physics.pan_start_offset = self.physics.camera_offset;
                Task::none()
            }
            Message::SpacePanRelease => {
                self.physics.is_panning = false;
                self.grid_cache.clear();
                self.save_current_layout();
                Task::none()
            }
            Message::SpaceCursorMove(screen_pt) => {
                if let Some(origin) = self.physics.press_origin_screen {
                    self.physics.drag_moved_dist = self
                        .physics
                        .drag_moved_dist
                        .max((screen_pt.x - origin.x).hypot(screen_pt.y - origin.y));
                }

                if let Some(drag_id) = self.physics.dragging_id {
                    let world_pt = self.physics.screen_to_world(screen_pt);
                    let target_x = world_pt.x + self.physics.drag_offset_world.x;
                    let target_y = world_pt.y + self.physics.drag_offset_world.y;
                    if let Some(b) = self.physics.bubbles.iter_mut().find(|b| b.id == drag_id) {
                        b.vx = (target_x - b.x) * 14.0;
                        b.vy = (target_y - b.y) * 14.0;
                        b.x = target_x;
                        b.y = target_y;
                    }
                } else if self.physics.is_panning {
                    let dx = screen_pt.x - self.physics.pan_start_screen.x;
                    let dy = screen_pt.y - self.physics.pan_start_screen.y;
                    self.physics.camera_offset = Vector::new(
                        self.physics.pan_start_offset.x + dx,
                        self.physics.pan_start_offset.y + dy,
                    );
                    self.grid_cache.clear();
                }
                Task::none()
            }
            Message::SpaceLeftRelease(_pt) => {
                let dragged = self.physics.dragging_id.take();
                self.physics.is_panning = false;
                let moved = self.physics.drag_moved_dist;
                self.physics.press_origin_screen = None;
                self.physics.drag_moved_dist = 0.0;

                // Crisp click without dragging -> dive inside the bubble!
                if let Some(bubble_id) = dragged {
                    if moved < 7.0 {
                        return self.update(Message::OpenBubble(bubble_id));
                    }
                    self.save_current_layout();
                }
                Task::none()
            }

            // --- Spark Capture ---
            Message::SparkInputChanged(s) => {
                self.spark_input = s;
                Task::none()
            }
            Message::SubmitSpark => {
                let title = self.spark_input.trim().to_string();
                if title.is_empty() {
                    return Task::none();
                }
                // Spawn right at the currently visible camera center unless user double-clicked a spot
                if self.physics.next_spawn_world.is_none() {
                    let mut pt = self.physics.visible_center_world();
                    let n = self.physics.bubbles.len() as f32;
                    if self
                        .physics
                        .bubbles
                        .iter()
                        .any(|b| (b.x - pt.x).hypot(b.y - pt.y) < 42.0)
                    {
                        let angle = n * 2.399_963_2;
                        pt.x += angle.cos() * 48.0;
                        pt.y += angle.sin() * 48.0;
                    }
                    self.physics.next_spawn_world = Some(pt);
                }
                let res = self.pm.as_mut().map(|pm| pm.create_idea(&title, ""));
                match res {
                    Some(Ok(node)) => {
                        self.spark_input.clear();
                        if let Some(filter_key) = self.aspect_filter.clone()
                            && let Some(pm) = self.pm.as_mut()
                        {
                            let _ = pm.set_project_aspects(node.id, &[filter_key]);
                        }
                        self.refresh_all();
                        self.save_current_layout();
                        if let Some(b) = self.physics.bubbles.iter().find(|b| b.id == node.id) {
                            let pt = iced::Point::new(b.x, b.y);
                            let col = b.aspect_color;
                            self.physics.emit_ripple_world(pt, col);
                        }
                        self.show_toast(
                            format!("Бульбашка «{}» у просторі", node.title),
                            ToastKind::Success,
                        );
                    }
                    Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                    None => {}
                }
                Task::none()
            }

            // --- Top-Right Search & Menu ---
            Message::ToggleMenu => {
                self.menu_open = !self.menu_open;
                Task::none()
            }
            Message::ToggleSearch => {
                self.search_open = !self.search_open;
                if self.search_open {
                    iced::widget::operation::focus(self.search_input_id.clone())
                } else {
                    self.search_query.clear();
                    self.apply_space_filters();
                    Task::none()
                }
            }
            Message::SearchQueryChanged(q) => {
                self.search_query = q;
                self.apply_space_filters();
                Task::none()
            }
            Message::ClearSearch => {
                self.search_query.clear();
                self.apply_space_filters();
                Task::none()
            }

            // --- Bubble Inner World Navigation (Combo 1+2) ---
            Message::OpenBubble(id) => {
                self.menu_open = false;
                self.open_bubble_id = Some(id);
                self.bubble_section = BubbleSection::Fog;
                self.load_bubble_details(id, true);
                Task::none()
            }
            Message::CloseBubble => {
                self.flush_pending_answer_save();
                self.open_bubble_id = None;
                self.detail_passport = None;
                self.detail_pool.clear();
                self.answer_drafts.clear();
                self.focused_question_key = None;
                self.physics.last_tick = None;
                self.refresh_all();
                Task::none()
            }
            Message::SetBubbleSection(sec) => {
                self.flush_pending_answer_save();
                self.bubble_section = sec;
                if let Some(id) = self.open_bubble_id {
                    self.load_bubble_details(id, false);
                }
                Task::none()
            }
            Message::ToggleShowAspectPicker => {
                self.show_aspect_picker = !self.show_aspect_picker;
                Task::none()
            }
            Message::ToggleChronicleExpanded => {
                self.chronicle_expanded = !self.chronicle_expanded;
                Task::none()
            }

            // --- Aspect Composition (1..3) & Focus-Mode Debounced Autosave ---
            Message::ToggleProjectAspect(aspect_key) => {
                self.flush_pending_answer_save();
                if let Some(pid) = self.open_bubble_id {
                    let res = self
                        .pm
                        .as_mut()
                        .map(|pm| pm.toggle_project_aspect(pid, &aspect_key));
                    match res {
                        Some(Ok(list)) => {
                            if list.len() == 1 {
                                self.show_toast(
                                    format!("Підключено аспект «{}» — питання готові", list[0].title),
                                    ToastKind::Success,
                                );
                            }
                            self.refresh_all();
                        }
                        Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Warning),
                        None => {}
                    }
                }
                Task::none()
            }
            Message::SetPrimaryAspect(aspect_key) => {
                self.flush_pending_answer_save();
                if let Some(pid) = self.open_bubble_id {
                    let res = self
                        .pm
                        .as_mut()
                        .map(|pm| pm.set_primary_project_aspect(pid, &aspect_key));
                    match res {
                        Some(Ok(list)) => {
                            if let Some(first) = list.first() {
                                self.show_toast(
                                    format!("Головний аспект: «{}»", first.title),
                                    ToastKind::Success,
                                );
                            }
                            self.refresh_all();
                        }
                        Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                        None => {}
                    }
                }
                Task::none()
            }
            Message::DrawChallengeCard(scope_opt) => {
                self.flush_pending_answer_save();
                if let Some(pid) = self.open_bubble_id
                    && let Some(pm) = self.pm.as_ref()
                {
                    match pm.draw_next_challenge_card(pid, scope_opt.as_deref()) {
                        Ok(Some(card)) => {
                            let key = card.card_key.clone();
                            if !self.detail_pool.iter().any(|q| q.question_key == key) {
                                self.detail_pool.push(PoolQuestionItem {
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
                                    answer_text: card.answer_text.clone(),
                                    is_preserved_history: false,
                                });
                            }
                            self.answer_drafts
                                .entry(key.clone())
                                .or_insert(card.answer_text);
                            self.bubble_section = BubbleSection::Fog;
                            self.set_focus_question_internal(Some(key));
                            self.show_toast(
                                format!("Карта виклику: «{}»", card.passport_label),
                                ToastKind::Success,
                            );
                        }
                        Ok(None) => self.show_toast(
                            "Усі карти цієї колоди вже пройдено!",
                            ToastKind::Success,
                        ),
                        Err(e) => self.show_toast(e.to_string(), ToastKind::Error),
                    }
                }
                Task::none()
            }
            Message::ToggleShowBricks => {
                self.show_bricks = !self.show_bricks;
                Task::none()
            }
            Message::ApplyBrickContour(kind, text) => {
                if let Some(pid) = self.open_bubble_id {
                    let res = self
                        .pm
                        .as_mut()
                        .map(|pm| pm.add_contour_item(pid, kind, &text, None));
                    match res {
                        Some(Ok(_)) => {
                            self.refresh_all();
                            self.show_toast("Цеглинку додано в Контур", ToastKind::Success);
                        }
                        Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                        None => {}
                    }
                }
                Task::none()
            }
            Message::ApplyBrickDilemma(idx) => {
                if let Some(pid) = self.open_bubble_id
                    && let Some(brick) = self.detail_bricks.dilemmas.get(idx).cloned()
                {
                    let res = self
                        .pm
                        .as_mut()
                        .map(|pm| pm.create_dilemma(pid, &brick.question, brick.options));
                    match res {
                        Some(Ok(_)) => {
                            self.refresh_all();
                            self.show_toast(
                                format!("Дилему «{}» додано в Лабораторію", brick.question),
                                ToastKind::Success,
                            );
                        }
                        Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                        None => {}
                    }
                }
                Task::none()
            }
            Message::ApplyBrickStep(title) => {
                if let Some(pid) = self.open_bubble_id {
                    let res = self.pm.as_mut().map(|pm| pm.create_turn_step(pid, &title));
                    match res {
                        Some(Ok(_)) => {
                            self.refresh_all();
                            self.show_toast("Крок із цеглинки додано у виток", ToastKind::Success);
                        }
                        Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                        None => {}
                    }
                }
                Task::none()
            }
            Message::FocusQuestion(q_key) => {
                self.flush_pending_answer_save();
                self.set_focus_question_internal(Some(q_key));
                Task::none()
            }
            Message::FocusEditorAction(action) => {
                let is_edit = action.is_edit();
                self.focus_editor.perform(action);
                if is_edit {
                    self.mark_focused_answer_dirty();
                }
                Task::none()
            }
            Message::FocusNextQuestion => {
                self.flush_pending_answer_save();
                if self.detail_pool.is_empty() {
                    return Task::none();
                }
                let cur_idx = self
                    .focused_question_key
                    .as_ref()
                    .and_then(|k| self.detail_pool.iter().position(|q| &q.question_key == k))
                    .unwrap_or(0);

                // Prefer the next unanswered question after current; otherwise next in order;
                // if all answered and at the end, invite moving to Analogues!
                let next_unanswered = self
                    .detail_pool
                    .iter()
                    .enumerate()
                    .skip(cur_idx + 1)
                    .find(|(_, q)| q.answer_text.trim().is_empty())
                    .or_else(|| {
                        self.detail_pool
                            .iter()
                            .enumerate()
                            .take(cur_idx)
                            .find(|(_, q)| q.answer_text.trim().is_empty())
                    })
                    .map(|(_, q)| q.question_key.clone());

                if let Some(key) = next_unanswered {
                    self.set_focus_question_internal(Some(key));
                } else if cur_idx + 1 < self.detail_pool.len() {
                    let key = self.detail_pool[cur_idx + 1].question_key.clone();
                    self.set_focus_question_internal(Some(key));
                } else {
                    self.bubble_section = BubbleSection::Analogues;
                    self.show_toast(
                        "Усі питання пройдено! Переходимо до Аналогів та Контуру можливостей",
                        ToastKind::Success,
                    );
                }
                Task::none()
            }


            _ => Task::none(),
        }
    }
}
