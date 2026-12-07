use iced::widget::{Space, checkbox, column, container, mouse_area, row, text};
use iced::{Alignment, Background, Border, Color, Element, Font, Length, Padding};
use pm_core::TurnReleasePreview;

use crate::design::fonts::FontChoice;
use crate::design::theme::CodexPalette;
use crate::design::{icons, ui_kit as ui};
use crate::i18n::Language;
use crate::message::Message;
use crate::space::parse_hex_color;
use crate::state::{App, Modal, ToastKind};

pub fn app_menu_overlay(app: &App) -> Element<'_, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();
    let p_card = pal.clone();

    let item = |icon_bytes: &'static [u8], label: &'static str, msg: Message| -> Element<'_, Message> {
        ui::ghost_btn(
            pal,
            row![
                icons::icon(icon_bytes, 14.0, pal.txt_secondary),
                text(label).size(13).font(ui_font).color(pal.txt_primary),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            [8, 12],
            msg,
        )
        .width(Length::Fill)
        .into()
    };

    let menu_card = container(
        column![
            item(icons::DATABASE, t.menu_profiles, Message::OpenProfilesModal),
            item(icons::LAYERS, t.menu_library, Message::OpenAspectLibraryModal),
            ui::h_rule(pal),
            item(icons::EXPORT, t.menu_export_json, Message::ExportJsonSnapshot),
            item(icons::IMPORT, t.menu_import_json, Message::ImportJsonSnapshot),
            item(icons::EXPORT, t.menu_export_md, Message::ExportAllMarkdown),
            item(icons::IMPORT, t.menu_import_md, Message::ImportMarkdown),
            item(icons::SETTINGS, t.menu_settings, Message::OpenSettingsModal),
        ]
        .spacing(2)
        .width(Length::Fixed(255.0)),
    )
    .padding(6)
    .style(move |_| p_card.modal_style());

    mouse_area(
        container(menu_card)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding {
                top: 56.0,
                right: 16.0,
                bottom: 16.0,
                left: 16.0,
            }),
    )
    .on_press(Message::CloseOverlays)
    .into()
}

pub fn modal_overlay<'a>(app: &'a App, modal: &'a Modal) -> Element<'a, Message> {
    let p_box = app.palette.clone();

    let inner: Element<'a, Message> = match modal {
        Modal::RenameIdea => rename_idea_modal(app),
        Modal::SafeDelete { impact, node_title } => safe_delete_modal(app, impact, node_title),
        Modal::CreateDilemma => create_dilemma_modal(app),
        Modal::ResolveDilemma {
            chosen_option_label,
            ..
        } => resolve_dilemma_modal(app, chosen_option_label),
        Modal::StuckHelper => stuck_helper_modal(app),
        Modal::CompleteTurn { preview } => complete_turn_modal(app, *preview),
        Modal::AspectLibrary => aspect_library_modal(app),
        Modal::Profiles => profiles_modal(app),
        Modal::Settings => settings_modal(app),
    };

    let max_w = match modal {
        Modal::AspectLibrary => 780.0,
        Modal::CreateDilemma | Modal::Profiles => 580.0,
        Modal::StuckHelper | Modal::Settings => 560.0,
        Modal::CompleteTurn { .. } => 540.0,
        _ => 480.0,
    };

    let dialog = mouse_area(
        container(inner)
            .max_width(max_w)
            .padding(20)
            .style(move |_| p_box.modal_style()),
    )
    .on_press(Message::Noop);

    mouse_area(
        container(dialog)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.01, 0.01, 0.03, 0.72))),
                ..Default::default()
            }),
    )
    .on_press(Message::CloseOverlays)
    .into()
}

fn modal_header<'a>(app: &'a App, title: &'a str) -> Element<'a, Message> {
    let pal = &app.palette;
    let ui_semibold = app.ui_config.font_choice.semibold();
    row![
        text(title)
            .size(16)
            .font(ui_semibold)
            .color(pal.txt_primary),
        Space::new().width(Length::Fill),
        ui::ghost_btn(
            pal,
            icons::icon(icons::CLOSE, 14.0, pal.txt_secondary),
            [4, 6],
            Message::CloseOverlays,
        ),
    ]
    .align_y(Alignment::Center)
    .into()
}

fn rename_idea_modal(app: &App) -> Element<'_, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();

    column![
        modal_header(app, t.modal_rename_title),
        ui::input(
            pal,
            t.modal_rename_ph,
            &app.rename_title,
            ui_font,
            13.0,
            [8, 10],
            Message::RenameTitleChanged,
        )
        .on_submit(Message::SubmitRename),
        ui::input(
            pal,
            t.modal_rename_desc_ph,
            &app.rename_desc,
            ui_font,
            13.0,
            [8, 10],
            Message::RenameDescChanged,
        )
        .on_submit(Message::SubmitRename),
        row![
            Space::new().width(Length::Fill),
            ui::secondary_btn(
                pal,
                text(t.btn_cancel).size(12).font(ui_font),
                [7, 14],
                Message::CloseOverlays,
            ),
            ui::primary_btn(
                pal,
                text(t.btn_save).size(12).font(ui_font),
                [7, 16],
                Message::SubmitRename,
            ),
        ]
        .spacing(8),
    ]
    .spacing(12)
    .into()
}

fn safe_delete_modal<'a>(
    app: &'a App,
    impact: &'a pm_core::DeleteImpact,
    title: &'a str,
) -> Element<'a, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();

    column![
        modal_header(app, t.modal_delete_title),
        text(format!(
            "«{title}» ({})",
            impact.total_descendants
        ))
        .size(13)
        .font(ui_font)
        .color(pal.txt_secondary),
        row![
            Space::new().width(Length::Fill),
            ui::secondary_btn(
                pal,
                text(t.btn_cancel).size(12).font(ui_font),
                [7, 14],
                Message::CloseOverlays,
            ),
            ui::danger_btn(
                pal,
                text(t.btn_delete_forever).size(12).font(ui_font),
                [7, 14],
                Message::ConfirmDeleteIdea(impact.node_id),
            ),
        ]
        .spacing(8),
    ]
    .spacing(14)
    .into()
}

fn create_dilemma_modal(app: &App) -> Element<'_, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();
    let ui_semibold = app.ui_config.font_choice.semibold();

    let option_row = |title_lbl: &'static str,
                      vals: &(String, String, String),
                      on_lbl: fn(String) -> Message,
                      on_pros: fn(String) -> Message,
                      on_cost: fn(String) -> Message|
     -> Element<'_, Message> {
        ui::card(
            pal,
            column![
                text(title_lbl).size(11).font(ui_semibold).color(pal.gold),
                ui::input(pal, t.opt_name_ph, &vals.0, ui_font, 12.0, [6, 9], on_lbl),
                row![
                    ui::input(pal, t.opt_pros_ph, &vals.1, ui_font, 12.0, [6, 9], on_pros)
                        .width(Length::Fill),
                    ui::input(pal, t.opt_cost_ph, &vals.2, ui_font, 12.0, [6, 9], on_cost)
                        .width(Length::Fill),
                ]
                .spacing(6),
            ]
            .spacing(6),
            10,
            false,
        )
        .into()
    };

    column![
        modal_header(app, t.modal_dilemma_title),
        text(t.modal_dilemma_sub)
            .size(12)
            .font(ui_font)
            .color(pal.txt_secondary),
        ui::input(
            pal,
            t.modal_dilemma_q_ph,
            &app.dilemma_question,
            ui_font,
            13.0,
            [8, 10],
            Message::DilemmaQuestionChanged,
        ),
        option_row(
            t.opt_a,
            &app.dilemma_opt_a,
            Message::DilemmaOptALabelChanged,
            Message::DilemmaOptAProsChanged,
            Message::DilemmaOptACostChanged,
        ),
        option_row(
            t.opt_b,
            &app.dilemma_opt_b,
            Message::DilemmaOptBLabelChanged,
            Message::DilemmaOptBProsChanged,
            Message::DilemmaOptBCostChanged,
        ),
        option_row(
            t.opt_c,
            &app.dilemma_opt_c,
            Message::DilemmaOptCLabelChanged,
            Message::DilemmaOptCProsChanged,
            Message::DilemmaOptCCostChanged,
        ),
        row![
            Space::new().width(Length::Fill),
            ui::secondary_btn(
                pal,
                text(t.btn_cancel).size(12).font(ui_font),
                [7, 14],
                Message::CloseOverlays,
            ),
            ui::primary_btn(
                pal,
                text(t.btn_open_dilemma).size(12).font(ui_semibold),
                [7, 16],
                Message::SubmitDilemma,
            ),
        ]
        .spacing(8),
    ]
    .spacing(10)
    .into()
}

fn resolve_dilemma_modal<'a>(app: &'a App, chosen_option: &'a str) -> Element<'a, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();
    let ui_semibold = app.ui_config.font_choice.semibold();

    column![
        modal_header(app, t.modal_resolve_title),
        text(format!("{} «{chosen_option}»", t.winner_prefix))
            .size(14)
            .font(ui_semibold)
            .color(pal.emerald),
        text(t.modal_resolve_sub)
            .size(12)
            .font(ui_font)
            .color(pal.txt_secondary),
        ui::input(
            pal,
            t.modal_resolve_ph,
            &app.resolve_rationale,
            ui_font,
            13.0,
            [8, 10],
            Message::ResolveRationaleChanged,
        )
        .on_submit(Message::ConfirmResolveDilemma),
        row![
            Space::new().width(Length::Fill),
            ui::secondary_btn(
                pal,
                text(t.btn_cancel).size(12).font(ui_font),
                [7, 14],
                Message::CloseOverlays,
            ),
            ui::primary_btn(
                pal,
                text(t.btn_lock_decision).size(12).font(ui_semibold),
                [7, 16],
                Message::ConfirmResolveDilemma,
            ),
        ]
        .spacing(8),
    ]
    .spacing(12)
    .into()
}

fn stuck_helper_modal(app: &App) -> Element<'_, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();
    let ui_semibold = app.ui_config.font_choice.semibold();

    let incomplete_steps: Vec<_> = app
        .detail_passport
        .as_ref()
        .map(|p| {
            p.active_turn_steps
                .iter()
                .filter(|s| !s.is_completed)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let mut exit1_body = column![
        text(t.stuck_1_title)
            .size(13)
            .font(ui_semibold)
            .color(pal.gold),
    ]
    .spacing(8);

    if incomplete_steps.is_empty() {
        exit1_body = exit1_body.push(
            text(t.stuck_1_empty)
                .size(12)
                .font(ui_font)
                .color(pal.txt_secondary),
        );
    } else {
        let mut step_list = column![].spacing(4).width(Length::Fill);
        for s in &incomplete_steps {
            let selected = app.stuck_step_id == Some(s.id);
            step_list = step_list.push(
                ui::pill_btn(
                    pal,
                    row![
                        text(if selected { "●" } else { "○" })
                            .size(10)
                            .color(if selected { pal.gold } else { pal.txt_dim }),
                        text(&s.title).size(12).font(ui_font).color(if selected {
                            pal.txt_primary
                        } else {
                            pal.txt_secondary
                        }),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                    [5, 9],
                    selected,
                    Message::StuckSelectStep(s.id),
                )
                .width(Length::Fill),
            );
        }

        exit1_body = exit1_body
            .push(
                text(t.stuck_1_sub)
                    .size(11.5)
                    .font(ui_font)
                    .color(pal.txt_secondary),
            )
            .push(ui::scroll_y(pal, step_list).height(Length::Fixed(84.0)))
            .push(ui::input(
                pal,
                t.stuck_m1_ph,
                &app.stuck_micro_1,
                ui_font,
                12.5,
                [6, 9],
                Message::StuckMicro1Changed,
            ))
            .push(ui::input(
                pal,
                t.stuck_m2_ph,
                &app.stuck_micro_2,
                ui_font,
                12.5,
                [6, 9],
                Message::StuckMicro2Changed,
            ))
            .push(
                row![
                    ui::input(
                        pal,
                        t.stuck_m3_ph,
                        &app.stuck_micro_3,
                        ui_font,
                        12.5,
                        [6, 9],
                        Message::StuckMicro3Changed,
                    )
                    .on_submit(Message::StuckSplitStepConfirm)
                    .width(Length::Fill),
                    ui::primary_btn(
                        pal,
                        text(t.btn_split_step).size(12).font(ui_semibold),
                        [6, 14],
                        Message::StuckSplitStepConfirm,
                    ),
                ]
                .spacing(8),
            );
    }

    let exit1_card = ui::card(pal, exit1_body, 12, false);

    let exit2_card = ui::card(
        pal,
        row![
            column![
                text(t.stuck_2_title)
                    .size(13)
                    .font(ui_semibold)
                    .color(pal.txt_primary),
                text(t.stuck_2_sub)
                    .size(11.5)
                    .font(ui_font)
                    .color(pal.txt_secondary),
            ]
            .spacing(3)
            .width(Length::Fill),
            ui::secondary_btn(
                pal,
                text(t.btn_to_dilemma).size(12).font(ui_semibold),
                [7, 12],
                Message::StuckToDilemma,
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        12,
        false,
    );

    let anchor_reminder = app
        .detail_passport
        .as_ref()
        .and_then(|p| p.core_anchors.first())
        .map(|a| format!("{}: {}", a.passport_label, a.answer_text));

    let mut exit3_left = column![
        text(t.stuck_3_title)
            .size(13)
            .font(ui_semibold)
            .color(pal.txt_primary),
        text(t.stuck_3_sub)
            .size(11.5)
            .font(ui_font)
            .color(pal.txt_secondary),
    ]
    .spacing(3)
    .width(Length::Fill);

    if let Some(rem) = anchor_reminder {
        exit3_left = exit3_left.push(text(rem).size(11.5).font(ui_font).color(pal.emerald));
    }

    let exit3_card = ui::card(
        pal,
        row![
            exit3_left,
            ui::secondary_btn(
                pal,
                text(t.btn_simplify_turn).size(12).font(ui_semibold),
                [7, 12],
                Message::StuckSimplifyTurn,
            ),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        12,
        false,
    );

    column![
        modal_header(app, t.modal_stuck_title),
        text(t.modal_stuck_sub)
            .size(12)
            .font(ui_font)
            .color(pal.txt_secondary),
        exit1_card,
        exit2_card,
        exit3_card,
    ]
    .spacing(10)
    .into()
}

fn complete_turn_modal(app: &App, preview: TurnReleasePreview) -> Element<'_, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();
    let ui_semibold = app.ui_config.font_choice.semibold();
    let mono_font = crate::design::fonts::FONT_FIRA_REGULAR;
    let cur_num = preview.turn_number;

    let stats_strip = ui::card(
        pal,
        row![
            text(format!("✓ {}: {}", t.stat_done, preview.completed_steps))
                .size(12)
                .font(mono_font)
                .color(pal.emerald),
            text(format!("○ {}: {}", t.stat_wip, preview.unfinished_steps))
                .size(12)
                .font(mono_font)
                .color(if preview.unfinished_steps > 0 {
                    pal.gold
                } else {
                    pal.txt_dim
                }),
            text(format!("? {}: {}", t.stat_dilemmas, preview.open_dilemmas))
                .size(12)
                .font(mono_font)
                .color(if preview.open_dilemmas > 0 {
                    pal.amber
                } else {
                    pal.txt_dim
                }),
        ]
        .spacing(16)
        .align_y(Alignment::Center),
        [9, 12],
        false,
    );

    let mut body = column![
        modal_header(app, t.modal_turn_title),
        stats_strip,
        row![
            ui::input(
                pal,
                t.tag_ph,
                &app.complete_turn_version,
                mono_font,
                12.5,
                [8, 10],
                Message::CompleteTurnVersionChanged,
            )
            .width(Length::Fixed(130.0)),
            ui::input(
                pal,
                t.summary_ph,
                &app.complete_turn_summary,
                ui_font,
                13.0,
                [8, 10],
                Message::CompleteTurnSummaryChanged,
            )
            .width(Length::Fill),
        ]
        .spacing(8),
    ]
    .spacing(11);

    if preview.unfinished_steps > 0 || preview.open_dilemmas > 0 {
        let p_cb = pal.clone();
        body = body.push(
            checkbox(app.complete_turn_carry_over)
                .label(t.carry_over_lbl)
                .on_toggle(Message::CompleteTurnCarryOverToggled)
                .font(ui_font)
                .size(16)
                .text_size(12.5)
                .style(move |_t, s| p_cb.checkbox_style(s)),
        );
    }

    body = body
        .push(
            text(format!("{} {}", t.next_turn_lbl, cur_num + 1))
                .size(12)
                .font(ui_semibold)
                .color(pal.gold),
        )
        .push(ui::input(
            pal,
            t.next_turn_title_ph,
            &app.next_turn_title,
            ui_font,
            13.0,
            [8, 10],
            Message::NextTurnTitleChanged,
        ))
        .push(
            ui::input(
                pal,
                t.next_turn_goal_ph,
                &app.next_turn_goal,
                ui_font,
                13.0,
                [8, 10],
                Message::NextTurnGoalChanged,
            )
            .on_submit(Message::ConfirmCompleteTurn),
        )
        .push(
            row![
                Space::new().width(Length::Fill),
                ui::secondary_btn(
                    pal,
                    text(t.btn_keep_working).size(12).font(ui_font),
                    [7, 14],
                    Message::CloseOverlays,
                ),
                ui::primary_btn(
                    pal,
                    text(format!("{} {}", t.btn_alive_next, cur_num + 1))
                        .size(12)
                        .font(ui_semibold),
                    [7, 16],
                    Message::ConfirmCompleteTurn,
                ),
            ]
            .spacing(8),
        );

    body.into()
}

fn aspect_library_modal(app: &App) -> Element<'_, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();
    let ui_semibold = app.ui_config.font_choice.semibold();
    let mono_font = crate::design::fonts::FONT_FIRA_REGULAR;

    let mut left_list = column![].spacing(4).width(Length::Fixed(200.0));
    for a in &app.all_aspects {
        let selected = app.lib_selected_key.as_deref() == Some(a.key.as_str());
        let dot = parse_hex_color(Some(&a.color_hex));
        let label = t.aspect_title(&a.key, &a.title);
        left_list = left_list.push(
            ui::pill_btn(
                pal,
                row![
                    text("●").size(10).color(dot),
                    text(label).size(12).font(ui_font).color(if selected {
                        pal.gold
                    } else {
                        pal.txt_primary
                    }),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                [7, 10],
                selected,
                Message::SelectLibraryAspect(a.key.clone()),
            )
            .width(Length::Fill),
        );
    }
    left_list = left_list.push(
        ui::secondary_btn(
            pal,
            row![
                icons::icon(icons::PLUS, 12.0, pal.gold),
                text(t.btn_new_aspect)
                    .size(12)
                    .font(ui_semibold)
                    .color(pal.gold),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            [7, 10],
            Message::StartNewLibraryAspect,
        )
        .width(Length::Fill),
    );

    let is_custom_selected = app
        .lib_selected_key
        .as_deref()
        .and_then(|k| app.all_aspects.iter().find(|a| a.key == k))
        .is_some_and(|a| !a.is_builtin);

    let mut actions_row = row![ui::primary_btn(
        pal,
        text(t.btn_save_aspect).size(12).font(ui_semibold),
        [6, 14],
        Message::SaveLibraryAspect,
    )]
    .spacing(8);

    if is_custom_selected && let Some(k) = app.lib_selected_key.clone() {
        actions_row = actions_row.push(ui::danger_btn(
            pal,
            text(t.btn_del_custom).size(12).font(ui_font),
            [6, 12],
            Message::DeleteCustomLibraryAspect(k),
        ));
    }

    let mut q_list = column![].spacing(6).width(Length::Fill);
    for q in &app.lib_questions {
        let tier_txt = if q.tier == 1 { "T1" } else { "T2" };
        q_list = q_list.push(ui::card(
            pal,
            row![
                column![
                    row![
                        text(&q.passport_label)
                            .size(12)
                            .font(ui_semibold)
                            .color(pal.txt_primary),
                        text(tier_txt).size(10).font(mono_font).color(pal.gold),
                    ]
                    .spacing(8),
                    text(&q.prompt)
                        .size(11.5)
                        .font(ui_font)
                        .color(pal.txt_secondary),
                ]
                .spacing(3)
                .width(Length::Fill),
                ui::ghost_btn(
                    pal,
                    icons::icon(icons::TRASH, 12.0, pal.txt_dim),
                    [4, 6],
                    Message::DeleteLibraryQuestion(q.question_key.clone()),
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            [7, 10],
            false,
        ));
    }

    let mut right_col = column![
        row![
            ui::input(
                pal,
                t.opt_name_ph,
                &app.lib_aspect_title,
                ui_font,
                13.0,
                [7, 10],
                Message::LibAspectTitleChanged,
            )
            .width(Length::Fill),
            ui::input(
                pal,
                "#D8B168",
                &app.lib_aspect_color,
                mono_font,
                12.0,
                [7, 10],
                Message::LibAspectColorChanged,
            )
            .width(Length::Fixed(96.0)),
        ]
        .spacing(8),
        ui::input(
            pal,
            "...",
            &app.lib_aspect_hint,
            ui_font,
            12.0,
            [7, 10],
            Message::LibAspectHintChanged,
        ),
        ui::input(
            pal,
            "...",
            &app.lib_aspect_anchor,
            ui_font,
            12.0,
            [7, 10],
            Message::LibAspectAnchorChanged,
        ),
        actions_row,
    ]
    .spacing(8)
    .width(Length::Fill);

    if app.lib_selected_key.is_some() {
        right_col = right_col
            .push(ui::h_rule(pal))
            .push(
                text(t.pool_heading)
                    .size(12)
                    .font(ui_semibold)
                    .color(pal.gold),
            )
            .push(ui::scroll_y(pal, q_list).height(Length::Fixed(175.0)))
            .push(
                row![
                    ui::input(
                        pal,
                        t.opt_name_ph,
                        &app.lib_q_label,
                        ui_font,
                        12.0,
                        [6, 9],
                        Message::LibQuestionLabelChanged,
                    )
                    .width(Length::FillPortion(2)),
                    ui::pill_btn(
                        pal,
                        text("T1").size(11).font(mono_font),
                        [6, 10],
                        app.lib_q_tier == 1,
                        Message::LibQuestionTierChanged(1),
                    ),
                    ui::pill_btn(
                        pal,
                        text("T2").size(11).font(mono_font),
                        [6, 10],
                        app.lib_q_tier == 2,
                        Message::LibQuestionTierChanged(2),
                    ),
                ]
                .spacing(6),
            )
            .push(ui::input(
                pal,
                "?",
                &app.lib_q_prompt,
                ui_font,
                12.0,
                [6, 9],
                Message::LibQuestionPromptChanged,
            ))
            .push(
                row![
                    ui::input(
                        pal,
                        "...",
                        &app.lib_q_placeholder,
                        ui_font,
                        12.0,
                        [6, 9],
                        Message::LibQuestionPlaceholderChanged,
                    )
                    .on_submit(Message::AddLibraryQuestion)
                    .width(Length::Fill),
                    ui::primary_btn(
                        pal,
                        text(t.btn_add_question).size(12).font(ui_semibold),
                        [6, 12],
                        Message::AddLibraryQuestion,
                    ),
                ]
                .spacing(6),
            );
    }

    column![
        modal_header(app, t.modal_library_title),
        text(t.modal_library_sub)
            .size(12)
            .font(ui_font)
            .color(pal.txt_secondary),
        row![left_list, right_col].spacing(14),
    ]
    .spacing(12)
    .into()
}

fn profiles_modal(app: &App) -> Element<'_, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();
    let ui_semibold = app.ui_config.font_choice.semibold();
    let mono_font = crate::design::fonts::FONT_FIRA_REGULAR;

    let mut list = column![].spacing(6).width(Length::Fill);
    for p in &app.profiles {
        let active = p.entry.name == app.active_profile_name;
        let name = p.entry.name.clone();
        list = list.push(ui::card(
            pal,
            row![
                column![
                    text(&p.entry.name)
                        .size(13)
                        .font(ui_semibold)
                        .color(if active { pal.gold } else { pal.txt_primary }),
                    text(p.entry.db_path.display().to_string())
                        .size(10)
                        .font(mono_font)
                        .color(pal.txt_dim),
                ]
                .spacing(2)
                .width(Length::Fill),
                if active {
                    text(t.active_word)
                        .size(11)
                        .font(mono_font)
                        .color(pal.emerald)
                        .into()
                } else {
                    Element::from(ui::secondary_btn(
                        pal,
                        text(t.btn_select).size(11).font(ui_font),
                        [4, 10],
                        Message::SwitchProfile(name),
                    ))
                },
            ]
            .align_y(Alignment::Center),
            [8, 12],
            active,
        ));
    }

    column![
        modal_header(app, t.modal_profiles_title),
        ui::scroll_y(pal, list).height(Length::Fixed(160.0)),
        row![
            ui::input(
                pal,
                t.new_profile_ph,
                &app.new_profile_name,
                ui_font,
                12.0,
                [7, 10],
                Message::NewProfileNameChanged,
            )
            .on_submit(Message::CreateProfile)
            .width(Length::Fill),
            ui::primary_btn(
                pal,
                text(t.btn_create).size(12).font(ui_semibold),
                [7, 14],
                Message::CreateProfile,
            ),
        ]
        .spacing(8),
        ui::h_rule(pal),
        row![
            ui::input(
                pal,
                t.ext_db_ph,
                &app.attach_profile_name,
                ui_font,
                12.0,
                [7, 10],
                Message::AttachProfileNameChanged,
            )
            .width(Length::Fill),
            ui::secondary_btn(
                pal,
                text(t.btn_copy_db).size(11).font(ui_font),
                [7, 10],
                Message::AttachExternalDb {
                    copy_into_managed: true,
                },
            ),
            ui::secondary_btn(
                pal,
                text(t.btn_link_db).size(11).font(ui_font),
                [7, 10],
                Message::AttachExternalDb {
                    copy_into_managed: false,
                },
            ),
        ]
        .spacing(6),
        row![
            ui::secondary_btn(
                pal,
                text(t.btn_backup_db).size(12).font(ui_font),
                [7, 12],
                Message::BackupActiveProfile,
            ),
            ui::secondary_btn(
                pal,
                text(t.btn_restore_db).size(12).font(ui_font),
                [7, 12],
                Message::RestoreActiveProfile,
            ),
        ]
        .spacing(8),
    ]
    .spacing(12)
    .into()
}

fn settings_modal(app: &App) -> Element<'_, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();
    let ui_semibold = app.ui_config.font_choice.semibold();
    let mono_font = crate::design::fonts::FONT_FIRA_REGULAR;

    let mut lang_row = row![].spacing(6);
    for lang in Language::ALL {
        let active = app.ui_config.language == lang;
        lang_row = lang_row.push(ui::pill_btn(
            pal,
            text(lang.native_name()).size(12).font(ui_font).color(if active {
                pal.gold
            } else {
                pal.txt_primary
            }),
            [7, 12],
            active,
            Message::SelectLanguage(lang),
        ));
    }

    let mut font_row = row![].spacing(8);
    for choice in FontChoice::ALL {
        let active = app.ui_config.font_choice == choice;
        font_row = font_row.push(ui::pill_btn(
            pal,
            text(choice.to_string()).size(12).font(ui_font).color(if active {
                pal.gold
            } else {
                pal.txt_primary
            }),
            [7, 14],
            active,
            Message::SelectFont(choice),
        ));
    }

    column![
        modal_header(app, t.modal_settings_title),
        text(t.settings_language)
            .size(12)
            .font(ui_semibold)
            .color(pal.gold),
        lang_row,
        text(t.settings_font)
            .size(12)
            .font(ui_semibold)
            .color(pal.gold),
        font_row,
        text(format!("{}: {}", t.settings_active_db, app.active_db_path))
            .size(10.5)
            .font(mono_font)
            .color(pal.txt_dim),
    ]
    .spacing(12)
    .into()
}

pub fn toast_banner<'a>(
    pal: &CodexPalette,
    msg: &'a str,
    kind: ToastKind,
    ui_font: Font,
) -> Element<'a, Message> {
    let border_col = match kind {
        ToastKind::Success => pal.emerald,
        ToastKind::Warning => pal.amber,
        ToastKind::Error => pal.crimson,
    };
    let bg = Color::from_rgba(0.05, 0.06, 0.10, 0.94);

    let pill = container(
        row![
            text("●").size(10).color(border_col),
            text(msg).size(12).font(ui_font).color(pal.txt_primary),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding([9, 14])
    .style(move |_| container::Style {
        background: Some(Background::Color(bg)),
        border: Border {
            color: border_col,
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    });

    column![
        Space::new().height(Length::Fill),
        container(pill)
            .width(Length::Fill)
            .align_x(Alignment::End)
            .padding(Padding {
                top: 0.0,
                right: 20.0,
                bottom: 22.0,
                left: 20.0,
            }),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}
