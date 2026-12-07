use iced::widget::{Space, checkbox, column, container, progress_bar, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};
use pm_core::{IdeaPassportView, NodeType};

use crate::design::{icons, ui_kit as ui};
use crate::message::Message;
use crate::state::App;
use crate::view::bubble::bricks_panel;

/// Section IV: Active Evolution Turn, Hierarchical Goals/Steps Tree & Warm Solo-Companion Tools
pub(super) fn turn_steps_section<'a>(
    app: &'a App,
    passport: &'a IdeaPassportView,
) -> Element<'a, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();
    let ui_semibold = app.ui_config.font_choice.semibold();
    let mono_font = crate::design::fonts::FONT_FIRA_REGULAR;

    let done = passport.clarity.active_steps_done;
    let total = passport.clarity.active_steps_total;
    let ratio = if total == 0 {
        0.0
    } else {
        done as f32 / total as f32
    };
    let p_pb = pal.clone();

    let turn_meta = column![
        row![
            text(format!("{} {}", t.turn_word, passport.active_turn.turn_number))
                .size(14)
                .font(ui_semibold)
                .color(pal.gold),
            text(format!("· {done}/{total}"))
                .size(12)
                .font(mono_font)
                .color(pal.emerald),
            Space::new().width(Length::Fill),
            ui::secondary_btn(
                pal,
                text(t.btn_stuck).size(11.5).font(ui_semibold),
                [6, 11],
                Message::OpenStuckModal,
            ),
            ui::primary_btn(
                pal,
                text(format!(
                    "{} {}",
                    t.btn_alive_next,
                    passport.active_turn.turn_number + 1
                ))
                .size(11.5)
                .font(ui_semibold),
                [6, 12],
                Message::OpenCompleteTurnModal,
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        row![
            ui::input(
                pal,
                t.turn_title_ph,
                &app.turn_title_draft,
                ui_font,
                13.0,
                [7, 10],
                Message::TurnTitleDraftChanged,
            )
            .width(Length::FillPortion(2)),
            ui::input(
                pal,
                t.turn_goal_ph,
                &app.turn_goal_draft,
                ui_font,
                13.0,
                [7, 10],
                Message::TurnGoalDraftChanged,
            )
            .on_submit(Message::SaveTurnDetails)
            .width(Length::FillPortion(4)),
            ui::secondary_btn(
                pal,
                text(t.btn_ok).size(12).font(ui_semibold),
                [7, 12],
                Message::SaveTurnDetails,
            ),
        ]
        .spacing(6),
        row![
            ui::input(
                pal,
                t.resume_note_ph,
                &app.resume_note_draft,
                ui_font,
                12.5,
                [7, 10],
                Message::ResumeNoteDraftChanged,
            )
            .on_submit(Message::SaveResumeNote)
            .width(Length::Fill),
            ui::secondary_btn(
                pal,
                text(t.btn_save_note).size(11.5).font(ui_font),
                [7, 11],
                Message::SaveResumeNote,
            ),
        ]
        .spacing(6),
        progress_bar(0.0..=1.0, ratio)
            .length(Length::Fill)
            .girth(Length::Fixed(4.0))
            .style(move |_| p_pb.progress_bar_style()),
    ]
    .spacing(9);

    let mut out = column![turn_meta].spacing(12).width(Length::Fill);

    if let Some(focus_id) = passport.active_turn.focus_step_id
        && let Some(focus_step) = passport
            .active_turn_steps
            .iter()
            .find(|s| s.id == focus_id && !s.is_completed)
    {
        let p_fcb = pal.clone();
        let gold = pal.gold;
        let sid = focus_step.id;

        out = out.push(
            container(
                column![
                    row![
                        text(t.focus_today_hdr)
                            .size(10.5)
                            .font(mono_font)
                            .color(gold),
                        Space::new().width(Length::Fill),
                        ui::ghost_btn(
                            pal,
                            text(t.unpin_focus)
                                .size(10.5)
                                .font(ui_font)
                                .color(pal.txt_dim),
                            [2, 6],
                            Message::SetFocusStep(None),
                        ),
                    ]
                    .align_y(Alignment::Center),
                    checkbox(false)
                        .label(&focus_step.title)
                        .on_toggle(move |v| Message::ToggleStepCompleted(sid, v))
                        .font(ui_semibold)
                        .size(18)
                        .text_size(14)
                        .style(move |_t, s| p_fcb.checkbox_style(s)),
                ]
                .spacing(6),
            )
            .width(Length::Fill)
            .padding([10, 12])
            .style(move |_| container::Style {
                background: Some(Background::Color(Color { a: 0.10, ..gold })),
                border: Border {
                    color: Color { a: 0.45, ..gold },
                    width: 1.0,
                    radius: 10.0.into(),
                },
                ..Default::default()
            }),
        );
    }

    let add_controls = column![
        row![
            ui::input(
                pal,
                t.new_step_ph,
                &app.new_step_draft,
                ui_font,
                13.0,
                [8, 10],
                Message::NewStepDraftChanged,
            )
            .on_submit(Message::SubmitTurnStep)
            .width(Length::Fill),
            ui::primary_btn(
                pal,
                text(t.btn_add_step).size(12).font(ui_semibold),
                [8, 14],
                Message::SubmitTurnStep,
            ),
        ]
        .spacing(8),
        row![
            ui::input(
                pal,
                t.new_goal_ph,
                &app.new_milestone_draft,
                ui_font,
                12.5,
                [7, 10],
                Message::NewMilestoneDraftChanged,
            )
            .on_submit(Message::SubmitTurnMilestone)
            .width(Length::Fill),
            ui::secondary_btn(
                pal,
                text(t.btn_add_goal).size(12).font(ui_semibold),
                [7, 14],
                Message::SubmitTurnMilestone,
            ),
        ]
        .spacing(8),
    ]
    .spacing(7);

    out = out.push(add_controls);

    let mut tree_col = column![].spacing(6).width(Length::Fill);
    if passport.active_turn_tree.is_empty() {
        tree_col = tree_col.push(
            text(t.steps_empty_hint)
                .size(12.5)
                .font(ui_font)
                .color(pal.txt_dim),
        );
    } else {
        for tree_row in &passport.active_turn_tree {
            let indent = (tree_row.depth as f32) * 20.0;
            let nid = tree_row.node.id;

            match tree_row.node.node_type {
                NodeType::Milestone => {
                    let ms_done = tree_row.progress.completed;
                    let ms_total = tree_row.progress.total;
                    let all_done = ms_total > 0 && ms_done == ms_total;

                    let ms_header = container(
                        row![
                            text("◆")
                                .size(11)
                                .color(if all_done { pal.emerald } else { pal.gold }),
                            text(&tree_row.node.title)
                                .size(13.5)
                                .font(ui_semibold)
                                .color(if all_done {
                                    pal.emerald
                                } else {
                                    pal.txt_primary
                                })
                                .width(Length::Fill),
                            text(format!("{ms_done}/{ms_total}"))
                                .size(11)
                                .font(mono_font)
                                .color(if all_done { pal.emerald } else { pal.txt_dim }),
                            ui::ghost_btn(
                                pal,
                                text(t.btn_add_substep)
                                    .size(11)
                                    .font(ui_semibold)
                                    .color(pal.gold),
                                [3, 8],
                                Message::StartAddSubstep(nid),
                            ),
                            ui::ghost_btn(
                                pal,
                                icons::icon(icons::TRASH, 12.0, pal.txt_dim),
                                [3, 6],
                                Message::DeleteMilestoneDirect(nid),
                            ),
                        ]
                        .spacing(7)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::Fill)
                    .padding(Padding {
                        top: 7.0,
                        right: 10.0,
                        bottom: 7.0,
                        left: 10.0 + indent,
                    })
                    .style(|_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(
                            0.075, 0.085, 0.13, 0.72,
                        ))),
                        border: Border {
                            color: Color::from_rgba(1.0, 1.0, 1.0, 0.08),
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..Default::default()
                    });

                    tree_col = tree_col.push(ms_header);

                    if app.adding_substep_for == Some(nid) {
                        tree_col = tree_col.push(
                            container(
                                row![
                                    ui::input(
                                        pal,
                                        t.substep_ph,
                                        &app.substep_draft,
                                        ui_font,
                                        12.5,
                                        [6, 9],
                                        Message::SubstepDraftChanged,
                                    )
                                    .on_submit(Message::SubmitSubstep(nid))
                                    .width(Length::Fill),
                                    ui::primary_btn(
                                        pal,
                                        text(t.btn_add).size(11.5).font(ui_semibold),
                                        [6, 10],
                                        Message::SubmitSubstep(nid),
                                    ),
                                    ui::ghost_btn(
                                        pal,
                                        icons::icon(icons::CLOSE, 11.0, pal.txt_dim),
                                        [6, 8],
                                        Message::CancelAddSubstep,
                                    ),
                                ]
                                .spacing(6)
                                .align_y(Alignment::Center),
                            )
                            .width(Length::Fill)
                            .padding(Padding {
                                top: 2.0,
                                right: 0.0,
                                bottom: 2.0,
                                left: indent + 20.0,
                            }),
                        );
                    }
                }
                _ => {
                    let p_cb = pal.clone();
                    let is_focus = passport.active_turn.focus_step_id == Some(nid);

                    let mut step_row = row![
                        checkbox(tree_row.node.is_completed)
                            .label(&tree_row.node.title)
                            .on_toggle(move |v| Message::ToggleStepCompleted(nid, v))
                            .font(ui_font)
                            .size(17)
                            .text_size(13.5)
                            .style(move |_t, s| p_cb.checkbox_style(s)),
                        Space::new().width(Length::Fill),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center);

                    if !tree_row.node.is_completed {
                        step_row = step_row.push(ui::ghost_btn(
                            pal,
                            text(if is_focus { "★" } else { "☆" })
                                .size(13.5)
                                .color(if is_focus { pal.gold } else { pal.txt_dim }),
                            [3, 6],
                            Message::SetFocusStep(if is_focus { None } else { Some(nid) }),
                        ));
                    }

                    step_row = step_row.push(ui::ghost_btn(
                        pal,
                        icons::icon(icons::TRASH, 12.0, pal.txt_dim),
                        [4, 6],
                        Message::DeleteStepDirect(nid),
                    ));

                    tree_col = tree_col.push(
                        container(step_row)
                            .width(Length::Fill)
                            .padding(Padding {
                                top: 1.0,
                                right: 0.0,
                                bottom: 1.0,
                                left: indent,
                            }),
                    );
                }
            }
        }
    }

    out = out.push(tree_col);

    if !app.detail_bricks.steps.is_empty() {
        let items: Vec<(String, Message)> = app
            .detail_bricks
            .steps
            .iter()
            .map(|s| (format!("+ {s}"), Message::ApplyBrickStep(s.clone())))
            .collect();
        out = out.push(bricks_panel(app, t.bricks_steps_title, items));
    }

    if app.pm.as_ref().is_some_and(|p| p.has_undo_step()) {
        out = out.push(ui::ghost_btn(
            pal,
            row![
                icons::icon(icons::UNDO, 12.0, pal.gold),
                text(t.undo_step_btn)
                    .size(12)
                    .font(ui_font)
                    .color(pal.gold),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            [5, 10],
            Message::UndoLastStepDelete,
        ));
    }

    out.into()
}
