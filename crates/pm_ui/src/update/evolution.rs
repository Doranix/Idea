use iced::Task;
use pm_core::{ContourKind, DeleteStrategy, DilemmaOption};

use crate::message::Message;
use crate::state::{App, BubbleSection, Modal, ToastKind};

impl App {
    pub(super) fn update_evolution(&mut self, message: Message) -> Task<Message> {
        match message {
            // --- Analogue Dissection ---
            Message::AnalogueNameChanged(v) => {
                self.analogue_name = v;
                Task::none()
            }
            Message::AnalogueTakeChanged(v) => {
                self.analogue_take = v;
                Task::none()
            }
            Message::AnalogueRejectChanged(v) => {
                self.analogue_reject = v;
                Task::none()
            }
            Message::AnalogueEdgeChanged(v) => {
                self.analogue_edge = v;
                Task::none()
            }
            Message::SubmitAnalogue => {
                if let Some(pid) = self.open_bubble_id {
                    let res = self.pm.as_mut().map(|pm| {
                        pm.create_analogue(
                            pid,
                            &self.analogue_name,
                            &self.analogue_take,
                            &self.analogue_reject,
                            &self.analogue_edge,
                        )
                    });
                    match res {
                        Some(Ok(an)) => {
                            self.analogue_name.clear();
                            self.analogue_take.clear();
                            self.analogue_reject.clear();
                            self.analogue_edge.clear();
                            self.refresh_all();
                            self.show_toast(
                                format!("Аналог «{}» розібрано", an.name),
                                ToastKind::Success,
                            );
                        }
                        Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                        None => {}
                    }
                }
                Task::none()
            }
            Message::DeleteAnalogue(id) => {
                if let Some(pm) = self.pm.as_mut() {
                    let _ = pm.delete_analogue(id);
                }
                self.refresh_all();
                Task::none()
            }
            Message::PromoteAnalogueToContour(analogue_id, kind, text) => {
                if let Some(pid) = self.open_bubble_id {
                    let res = self
                        .pm
                        .as_mut()
                        .map(|pm| pm.add_contour_item(pid, kind, &text, Some(analogue_id)));
                    match res {
                        Some(Ok(_)) => {
                            self.refresh_all();
                            self.show_toast(
                                format!("Додано до «{}» у Контурі можливостей", kind.label_uk()),
                                ToastKind::Success,
                            );
                        }
                        Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                        None => {}
                    }
                }
                Task::none()
            }

            // --- Capability Contour ---
            Message::CapabilityDraftChanged(v) => {
                self.capability_draft = v;
                Task::none()
            }
            Message::TabooDraftChanged(v) => {
                self.taboo_draft = v;
                Task::none()
            }
            Message::EdgeDraftChanged(v) => {
                self.edge_draft = v;
                Task::none()
            }
            Message::SubmitContourItem(kind) => {
                if let Some(pid) = self.open_bubble_id {
                    let text = match kind {
                        ContourKind::Capability => self.capability_draft.clone(),
                        ContourKind::Taboo => self.taboo_draft.clone(),
                        ContourKind::Edge => self.edge_draft.clone(),
                    };
                    let res = self
                        .pm
                        .as_mut()
                        .map(|pm| pm.add_contour_item(pid, kind, &text, None));
                    match res {
                        Some(Ok(_)) => {
                            match kind {
                                ContourKind::Capability => self.capability_draft.clear(),
                                ContourKind::Taboo => self.taboo_draft.clear(),
                                ContourKind::Edge => self.edge_draft.clear(),
                            }
                            self.refresh_all();
                        }
                        Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                        None => {}
                    }
                }
                Task::none()
            }
            Message::SetContourBucket(item_id, bucket) => {
                if let Some(pm) = self.pm.as_mut() {
                    let _ = pm.set_contour_bucket(item_id, bucket);
                }
                self.refresh_all();
                self.show_toast(
                    format!("Перенесено в «{}»", bucket.label_uk()),
                    ToastKind::Success,
                );
                Task::none()
            }
            Message::DeleteContourItem(id) => {
                if let Some(pm) = self.pm.as_mut() {
                    let _ = pm.delete_contour_item(id);
                }
                self.refresh_all();
                Task::none()
            }
            Message::ConvertCapabilityToStep(contour_id) => {
                let res = self
                    .pm
                    .as_mut()
                    .map(|pm| pm.convert_capability_to_step(contour_id));
                match res {
                    Some(Ok(step)) => {
                        self.refresh_all();
                        self.show_toast(
                            format!("Крок «{}» додано в активний виток", step.title),
                            ToastKind::Success,
                        );
                    }
                    Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                    None => {}
                }
                Task::none()
            }

            // --- Dilemma Laboratory ---
            Message::OpenCreateDilemmaModal => {
                self.dilemma_question.clear();
                self.dilemma_opt_a = (String::new(), String::new(), String::new());
                self.dilemma_opt_b = (String::new(), String::new(), String::new());
                self.dilemma_opt_c = (String::new(), String::new(), String::new());
                self.active_modal = Some(Modal::CreateDilemma);
                Task::none()
            }
            Message::DilemmaQuestionChanged(v) => {
                self.dilemma_question = v;
                Task::none()
            }
            Message::DilemmaOptALabelChanged(v) => {
                self.dilemma_opt_a.0 = v;
                Task::none()
            }
            Message::DilemmaOptAProsChanged(v) => {
                self.dilemma_opt_a.1 = v;
                Task::none()
            }
            Message::DilemmaOptACostChanged(v) => {
                self.dilemma_opt_a.2 = v;
                Task::none()
            }
            Message::DilemmaOptBLabelChanged(v) => {
                self.dilemma_opt_b.0 = v;
                Task::none()
            }
            Message::DilemmaOptBProsChanged(v) => {
                self.dilemma_opt_b.1 = v;
                Task::none()
            }
            Message::DilemmaOptBCostChanged(v) => {
                self.dilemma_opt_b.2 = v;
                Task::none()
            }
            Message::DilemmaOptCLabelChanged(v) => {
                self.dilemma_opt_c.0 = v;
                Task::none()
            }
            Message::DilemmaOptCProsChanged(v) => {
                self.dilemma_opt_c.1 = v;
                Task::none()
            }
            Message::DilemmaOptCCostChanged(v) => {
                self.dilemma_opt_c.2 = v;
                Task::none()
            }
            Message::SubmitDilemma => {
                if let Some(pid) = self.open_bubble_id {
                    let options = [
                        &self.dilemma_opt_a,
                        &self.dilemma_opt_b,
                        &self.dilemma_opt_c,
                    ]
                    .into_iter()
                    .filter(|(lbl, _, _)| !lbl.trim().is_empty())
                    .map(|(lbl, pros, cost)| DilemmaOption::new(lbl, pros, cost))
                    .collect();

                    let res = self
                        .pm
                        .as_mut()
                        .map(|pm| pm.create_dilemma(pid, &self.dilemma_question, options));
                    match res {
                        Some(Ok(_)) => {
                            self.active_modal = None;
                            self.refresh_all();
                            self.show_toast("Дилему відкрито", ToastKind::Success);
                        }
                        Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                        None => {}
                    }
                }
                Task::none()
            }
            Message::OpenResolveDilemmaModal(dilemma_id, chosen_option_id, chosen_option_label) => {
                self.resolve_rationale.clear();
                self.active_modal = Some(Modal::ResolveDilemma {
                    dilemma_id,
                    chosen_option_id,
                    chosen_option_label,
                });
                Task::none()
            }
            Message::ResolveRationaleChanged(v) => {
                self.resolve_rationale = v;
                Task::none()
            }
            Message::ConfirmResolveDilemma => {
                if let Some(Modal::ResolveDilemma {
                    dilemma_id,
                    chosen_option_id,
                    chosen_option_label,
                }) = self.active_modal.clone()
                {
                    let pick = if chosen_option_id.is_empty() {
                        chosen_option_label.clone()
                    } else {
                        chosen_option_id
                    };
                    let res = self.pm.as_mut().map(|pm| {
                        pm.resolve_dilemma(dilemma_id, &pick, &self.resolve_rationale)
                    });
                    match res {
                        Some(Ok(())) => {
                            self.active_modal = None;
                            self.refresh_all();
                            self.show_toast(
                                format!("Рішення «{chosen_option_label}» зафіксовано у Паспорті"),
                                ToastKind::Success,
                            );
                        }
                        Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                        None => {}
                    }
                }
                Task::none()
            }
            Message::ReopenDilemma(id) => {
                if let Some(pm) = self.pm.as_mut() {
                    let _ = pm.reopen_dilemma(id);
                }
                self.refresh_all();
                Task::none()
            }
            Message::DeleteDilemma(id) => {
                if let Some(pm) = self.pm.as_mut() {
                    let _ = pm.delete_dilemma(id);
                }
                self.refresh_all();
                Task::none()
            }

            // --- Active Evolution Turn, Goals/Steps Tree & Warm Solo-Companion Tools ---
            Message::TurnTitleDraftChanged(v) => {
                self.turn_title_draft = v;
                Task::none()
            }
            Message::TurnGoalDraftChanged(v) => {
                self.turn_goal_draft = v;
                Task::none()
            }
            Message::SaveTurnDetails => {
                if let Some(turn_id) = self.detail_passport.as_ref().map(|p| p.active_turn.id) {
                    let res = self.pm.as_mut().map(|pm| {
                        pm.update_turn_details(turn_id, &self.turn_title_draft, &self.turn_goal_draft)
                    });
                    match res {
                        Some(Ok(_)) => {
                            self.refresh_all();
                            self.show_toast("Параметри витку оновлено", ToastKind::Success);
                        }
                        Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                        None => {}
                    }
                }
                Task::none()
            }
            Message::ResumeNoteDraftChanged(v) => {
                self.resume_note_draft = v;
                Task::none()
            }
            Message::SaveResumeNote => {
                if let Some(turn_id) = self.detail_passport.as_ref().map(|p| p.active_turn.id)
                    && let Some(pm) = self.pm.as_mut()
                {
                    match pm.update_turn_resume_note(turn_id, &self.resume_note_draft) {
                        Ok(()) => {
                            self.refresh_all();
                            self.show_toast("Записку на наступний раз збережено", ToastKind::Success);
                        }
                        Err(e) => self.show_toast(e.to_string(), ToastKind::Error),
                    }
                }
                Task::none()
            }
            Message::SetFocusStep(step_id) => {
                if let Some(turn_id) = self.detail_passport.as_ref().map(|p| p.active_turn.id)
                    && let Some(pm) = self.pm.as_mut()
                {
                    let _ = pm.set_turn_focus_step(turn_id, step_id);
                    self.refresh_all();
                }
                Task::none()
            }
            Message::NewStepDraftChanged(v) => {
                self.new_step_draft = v;
                Task::none()
            }
            Message::SubmitTurnStep => {
                if let Some(pid) = self.open_bubble_id {
                    let res = self
                        .pm
                        .as_mut()
                        .map(|pm| pm.create_turn_step(pid, &self.new_step_draft));
                    match res {
                        Some(Ok(_)) => {
                            self.new_step_draft.clear();
                            self.refresh_all();
                        }
                        Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                        None => {}
                    }
                }
                Task::none()
            }
            Message::NewMilestoneDraftChanged(v) => {
                self.new_milestone_draft = v;
                Task::none()
            }
            Message::SubmitTurnMilestone => {
                if let Some(pid) = self.open_bubble_id {
                    let res = self
                        .pm
                        .as_mut()
                        .map(|pm| pm.create_turn_milestone(pid, &self.new_milestone_draft));
                    match res {
                        Some(Ok(_)) => {
                            self.new_milestone_draft.clear();
                            self.refresh_all();
                        }
                        Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                        None => {}
                    }
                }
                Task::none()
            }
            Message::StartAddSubstep(ms_id) => {
                self.adding_substep_for = Some(ms_id);
                self.substep_draft.clear();
                Task::none()
            }
            Message::SubstepDraftChanged(v) => {
                self.substep_draft = v;
                Task::none()
            }
            Message::SubmitSubstep(ms_id) => {
                let res = self
                    .pm
                    .as_mut()
                    .map(|pm| pm.create_step_under_milestone(ms_id, &self.substep_draft));
                match res {
                    Some(Ok(_)) => {
                        self.substep_draft.clear();
                        self.refresh_all();
                    }
                    Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                    None => {}
                }
                Task::none()
            }
            Message::CancelAddSubstep => {
                self.adding_substep_for = None;
                self.substep_draft.clear();
                Task::none()
            }
            Message::ToggleStepCompleted(step_id, done) => {
                if let Some(pm) = self.pm.as_mut() {
                    let _ = pm.toggle_step_completed(step_id, done);
                }
                self.refresh_all();
                Task::none()
            }
            Message::DeleteStepDirect(step_id) => {
                let res = self
                    .pm
                    .as_mut()
                    .map(|pm| pm.delete_node(step_id, Some(DeleteStrategy::DeleteWithChildren)));
                match res {
                    Some(Ok(_)) => {
                        self.refresh_all();
                        self.show_toast("Крок видалено (Ctrl+Z — повернути)", ToastKind::Warning);
                    }
                    Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                    None => {}
                }
                Task::none()
            }
            Message::DeleteMilestoneDirect(ms_id) => {
                let res = self
                    .pm
                    .as_mut()
                    .map(|pm| pm.delete_node(ms_id, Some(DeleteStrategy::DeleteWithChildren)));
                match res {
                    Some(Ok(_)) => {
                        if self.adding_substep_for == Some(ms_id) {
                            self.adding_substep_for = None;
                        }
                        self.refresh_all();
                        self.show_toast("Ціль прибрано з витку", ToastKind::Warning);
                    }
                    Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                    None => {}
                }
                Task::none()
            }
            Message::UndoLastStepDelete => {
                let res = self.pm.as_mut().map(|pm| pm.undo_last_step_delete());
                match res {
                    Some(Ok(node)) => {
                        self.refresh_all();
                        self.show_toast(
                            format!("Крок «{}» відновлено", node.title),
                            ToastKind::Success,
                        );
                    }
                    Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Warning),
                    None => {}
                }
                Task::none()
            }

            // --- «Я застряг» Anti-Stuck Companion ---
            Message::OpenStuckModal => {
                self.stuck_micro_1.clear();
                self.stuck_micro_2.clear();
                self.stuck_micro_3.clear();
                // Pre-select the focused step, or the first incomplete step in this turn
                self.stuck_step_id = self.detail_passport.as_ref().and_then(|p| {
                    p.active_turn.focus_step_id.or_else(|| {
                        p.active_turn_steps
                            .iter()
                            .find(|s| !s.is_completed)
                            .map(|s| s.id)
                    })
                });
                self.active_modal = Some(Modal::StuckHelper);
                Task::none()
            }
            Message::StuckSelectStep(id) => {
                self.stuck_step_id = Some(id);
                Task::none()
            }
            Message::StuckMicro1Changed(v) => {
                self.stuck_micro_1 = v;
                Task::none()
            }
            Message::StuckMicro2Changed(v) => {
                self.stuck_micro_2 = v;
                Task::none()
            }
            Message::StuckMicro3Changed(v) => {
                self.stuck_micro_3 = v;
                Task::none()
            }
            Message::StuckSplitStepConfirm => {
                if let Some(step_id) = self.stuck_step_id {
                    let micros = vec![
                        self.stuck_micro_1.clone(),
                        self.stuck_micro_2.clone(),
                        self.stuck_micro_3.clone(),
                    ];
                    let res = self
                        .pm
                        .as_mut()
                        .map(|pm| pm.split_step_into_micro_steps(step_id, &micros));
                    match res {
                        Some(Ok(created)) => {
                            self.active_modal = None;
                            self.refresh_all();
                            self.show_toast(
                                format!(
                                    "Розбито на {} легк{} крок{} — перший уже у фокусі!",
                                    created.len(),
                                    if created.len() == 1 { "ий" } else { "их" },
                                    if created.len() == 1 { "" } else { "ів" }
                                ),
                                ToastKind::Success,
                            );
                        }
                        Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Warning),
                        None => {}
                    }
                }
                Task::none()
            }
            Message::StuckToDilemma => {
                self.active_modal = None;
                self.bubble_section = BubbleSection::Dilemmas;
                self.update(Message::OpenCreateDilemmaModal)
            }
            Message::StuckSimplifyTurn => {
                if let Some(pid) = self.open_bubble_id {
                    let res = self
                        .pm
                        .as_mut()
                        .map(|pm| pm.defer_unstarted_capabilities(pid));
                    match res {
                        Some(Ok(n)) => {
                            self.active_modal = None;
                            self.refresh_all();
                            let msg = if n == 0 {
                                "Усі активні можливості вже в роботі — тримай фокус на 1 кроці"
                                    .to_string()
                            } else {
                                format!(
                                    "Спростили виток: {n} можливостей спокійно перенесено в «На майбутнє»"
                                )
                            };
                            self.show_toast(msg, ToastKind::Success);
                        }
                        Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                        None => {}
                    }
                }
                Task::none()
            }

            // --- «Ожило! → Виток N+1» Gentle Transition ---
            Message::OpenCompleteTurnModal => {
                self.flush_pending_answer_save();
                if let Some(pid) = self.open_bubble_id
                    && let Some(pm) = self.pm.as_ref()
                {
                    let preview = pm.inspect_turn_release(pid).unwrap_or_default();
                    let next_num = preview.turn_number + 1;
                    self.complete_turn_version = format!("v0.{}", preview.turn_number);
                    self.complete_turn_summary.clear();
                    self.complete_turn_carry_over = true;
                    self.next_turn_title = format!("Еволюція {next_num}");
                    self.next_turn_goal.clear();
                    self.active_modal = Some(Modal::CompleteTurn { preview });
                }
                Task::none()
            }
            Message::CompleteTurnVersionChanged(v) => {
                self.complete_turn_version = v;
                Task::none()
            }
            Message::CompleteTurnSummaryChanged(v) => {
                self.complete_turn_summary = v;
                Task::none()
            }
            Message::CompleteTurnCarryOverToggled(v) => {
                self.complete_turn_carry_over = v;
                Task::none()
            }
            Message::NextTurnTitleChanged(v) => {
                self.next_turn_title = v;
                Task::none()
            }
            Message::NextTurnGoalChanged(v) => {
                self.next_turn_goal = v;
                Task::none()
            }
            Message::ConfirmCompleteTurn => {
                if let Some(pid) = self.open_bubble_id {
                    let res = self.pm.as_mut().map(|pm| {
                        pm.release_turn_and_start_next(
                            pid,
                            &self.complete_turn_version,
                            &self.complete_turn_summary,
                            self.complete_turn_carry_over,
                            &self.next_turn_title,
                            &self.next_turn_goal,
                        )
                    });
                    match res {
                        Some(Ok(next_turn)) => {
                            self.active_modal = None;
                            self.turn_title_draft = next_turn.title.clone();
                            self.turn_goal_draft = next_turn.goal.clone();
                            self.resume_note_draft.clear();
                            self.refresh_all();
                            self.show_toast(
                                format!(
                                    "Ожило! Відкрито Виток {}: «{}» — бульбашка наростила нові нерви.",
                                    next_turn.turn_number, next_turn.title
                                ),
                                ToastKind::Success,
                            );
                        }
                        Some(Err(e)) => self.show_toast(e.to_string(), ToastKind::Error),
                        None => {}
                    }
                }
                Task::none()
            }


            _ => Task::none(),
        }
    }
}
