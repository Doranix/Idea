mod evolution;
mod modals;
mod space;

use std::time::{Duration, Instant};

use iced::keyboard::{self, Modifiers, key::Named};
use iced::{Task, window};

use crate::message::Message;
use crate::state::{ANSWER_DEBOUNCE_MS, App, ToastKind};

impl App {
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Noop => Task::none(),
            Message::CloseOverlays => {
                self.menu_open = false;
                self.active_modal = None;
                Task::none()
            }

            // --- Frameless Window Chrome ---
            Message::TitlebarPressed => {
                let now = Instant::now();
                let is_double = self
                    .last_titlebar_click
                    .is_some_and(|prev| now.duration_since(prev) < Duration::from_millis(360));
                if is_double {
                    self.last_titlebar_click = None;
                    window::oldest().and_then(window::toggle_maximize)
                } else {
                    self.last_titlebar_click = Some(now);
                    window::oldest().and_then(window::drag)
                }
            }
            Message::MinimizeWindow => window::oldest().and_then(|id| window::minimize(id, true)),
            Message::ToggleMaximize => window::oldest().and_then(window::toggle_maximize),
            Message::DragResize(dir) => {
                window::oldest().and_then(move |id| window::drag_resize(id, dir))
            }
            Message::CloseWindow => {
                self.flush_pending_answer_save();
                self.save_current_layout();
                window::oldest().and_then(window::close)
            }

            // --- 60 FPS Animation Tick, 400ms Debounced Autosave & Toast Expiry ---
            Message::FrameTick(now) => {
                if self.open_bubble_id.is_none() && self.active_modal.is_none() {
                    self.physics.step(now);
                }
                if let Some((_, _, edited_at)) = self.pending_answer_save
                    && now.duration_since(edited_at) >= Duration::from_millis(ANSWER_DEBOUNCE_MS)
                {
                    self.flush_pending_answer_save();
                }
                if let Some((_, _, shown_at)) = &self.toast
                    && now.duration_since(*shown_at) >= Duration::from_secs(4)
                {
                    self.toast = None;
                }
                Task::none()
            }

            // --- Keyboard Shortcuts ---
            Message::KeyboardEvent(ev) => {
                if let keyboard::Event::KeyPressed { key, modifiers, .. } = ev {
                    let ctrl = modifiers.contains(Modifiers::CTRL)
                        || modifiers.contains(Modifiers::LOGO);

                    if key == keyboard::Key::Named(Named::Escape) {
                        if self.active_modal.is_some() || self.menu_open {
                            self.active_modal = None;
                            self.menu_open = false;
                        } else if self.open_bubble_id.is_some() {
                            return self.update(Message::CloseBubble);
                        } else if self.search_open {
                            self.search_open = false;
                            self.search_query.clear();
                            self.apply_space_filters();
                        } else if self.aspect_filter.is_some() {
                            self.aspect_filter = None;
                            self.apply_space_filters();
                        }
                        return Task::none();
                    }

                    if ctrl
                        && let keyboard::Key::Character(ref ch) = key
                    {
                        match ch.to_lowercase().as_str() {
                            "s" if self.open_bubble_id.is_some()
                                && self.active_modal.is_none() =>
                            {
                                self.flush_pending_answer_save();
                                self.show_toast("Усе збережено", ToastKind::Success);
                                return Task::none();
                            }
                            "f" => {
                                self.search_open = true;
                                return iced::widget::operation::focus(
                                    self.search_input_id.clone(),
                                );
                            }
                            "z" if self.open_bubble_id.is_some()
                                && self.active_modal.is_none()
                                && self.pm.as_ref().is_some_and(|p| p.has_undo_step()) =>
                            {
                                return self.update(Message::UndoLastStepDelete);
                            }
                            _ => {}
                        }
                    }
                }
                Task::none()
            }


            // --- Space, Spark, Search, Bubble Navigation & Focus Dialog ---
            msg @ (Message::SpaceResized(_)
            | Message::SpaceHoverChanged(_)
            | Message::SpaceZoom(_, _)
            | Message::ResetCamera
            | Message::FitAllBubbles
            | Message::SetAspectFilter(_)
            | Message::SpaceLeftPress(_)
            | Message::SpacePanPress(_)
            | Message::SpacePanRelease
            | Message::SpaceCursorMove(_)
            | Message::SpaceLeftRelease(_)
            | Message::SparkInputChanged(_)
            | Message::SubmitSpark
            | Message::ToggleMenu
            | Message::ToggleSearch
            | Message::SearchQueryChanged(_)
            | Message::ClearSearch
            | Message::OpenBubble(_)
            | Message::CloseBubble
            | Message::SetBubbleSection(_)
            | Message::ToggleShowAspectPicker
            | Message::ToggleChronicleExpanded
            | Message::ToggleProjectAspect(_)
            | Message::SetPrimaryAspect(_)
            | Message::DrawChallengeCard(_)
            | Message::ToggleShowBricks
            | Message::ApplyBrickContour(_, _)
            | Message::ApplyBrickDilemma(_)
            | Message::ApplyBrickStep(_)
            | Message::FocusQuestion(_)
            | Message::FocusEditorAction(_)
            | Message::FocusNextQuestion) => self.update_space(msg),

            // --- Analogues, Contour, Dilemmas, Turns, «Я застряг» & «Ожило!» ---
            msg @ (Message::AnalogueNameChanged(_)
            | Message::AnalogueTakeChanged(_)
            | Message::AnalogueRejectChanged(_)
            | Message::AnalogueEdgeChanged(_)
            | Message::SubmitAnalogue
            | Message::DeleteAnalogue(_)
            | Message::PromoteAnalogueToContour(_, _, _)
            | Message::CapabilityDraftChanged(_)
            | Message::TabooDraftChanged(_)
            | Message::EdgeDraftChanged(_)
            | Message::SubmitContourItem(_)
            | Message::SetContourBucket(_, _)
            | Message::DeleteContourItem(_)
            | Message::ConvertCapabilityToStep(_)
            | Message::OpenCreateDilemmaModal
            | Message::DilemmaQuestionChanged(_)
            | Message::DilemmaOptALabelChanged(_)
            | Message::DilemmaOptAProsChanged(_)
            | Message::DilemmaOptACostChanged(_)
            | Message::DilemmaOptBLabelChanged(_)
            | Message::DilemmaOptBProsChanged(_)
            | Message::DilemmaOptBCostChanged(_)
            | Message::DilemmaOptCLabelChanged(_)
            | Message::DilemmaOptCProsChanged(_)
            | Message::DilemmaOptCCostChanged(_)
            | Message::SubmitDilemma
            | Message::OpenResolveDilemmaModal(_, _, _)
            | Message::ResolveRationaleChanged(_)
            | Message::ConfirmResolveDilemma
            | Message::ReopenDilemma(_)
            | Message::DeleteDilemma(_)
            | Message::TurnTitleDraftChanged(_)
            | Message::TurnGoalDraftChanged(_)
            | Message::SaveTurnDetails
            | Message::ResumeNoteDraftChanged(_)
            | Message::SaveResumeNote
            | Message::SetFocusStep(_)
            | Message::NewStepDraftChanged(_)
            | Message::SubmitTurnStep
            | Message::NewMilestoneDraftChanged(_)
            | Message::SubmitTurnMilestone
            | Message::StartAddSubstep(_)
            | Message::SubstepDraftChanged(_)
            | Message::SubmitSubstep(_)
            | Message::CancelAddSubstep
            | Message::ToggleStepCompleted(_, _)
            | Message::DeleteStepDirect(_)
            | Message::DeleteMilestoneDirect(_)
            | Message::UndoLastStepDelete
            | Message::OpenStuckModal
            | Message::StuckSelectStep(_)
            | Message::StuckMicro1Changed(_)
            | Message::StuckMicro2Changed(_)
            | Message::StuckMicro3Changed(_)
            | Message::StuckSplitStepConfirm
            | Message::StuckToDilemma
            | Message::StuckSimplifyTurn
            | Message::OpenCompleteTurnModal
            | Message::CompleteTurnVersionChanged(_)
            | Message::CompleteTurnSummaryChanged(_)
            | Message::CompleteTurnCarryOverToggled(_)
            | Message::NextTurnTitleChanged(_)
            | Message::NextTurnGoalChanged(_)
            | Message::ConfirmCompleteTurn) => self.update_evolution(msg),

            // --- Aspect Library, Rename/Delete, Profiles, Backup, Export & Settings ---
            msg => self.update_modals(msg),
        }
    }
}
