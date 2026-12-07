use iced::widget::{Space, button, column, container, row, text, text_editor};
use iced::{Alignment, Background, Border, Color, Element, Length};
use pm_core::{IdeaPassportView, evaluate_answer_depth};

use crate::design::ui_kit as ui;
use crate::message::Message;
use crate::space::parse_hex_color;
use crate::state::App;
use crate::view::bubble::{draft_or_saved, single_line_preview};

/// True Focus Mode Dialog: Wave 1 (deduplicated core anchors) -> Wave 2 (depth) ->
/// On-demand Strength-Check Challenge Deck.
pub(super) fn focus_dialog_section<'a>(
    app: &'a App,
    passport: &'a IdeaPassportView,
) -> Element<'a, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();
    let ui_semibold = app.ui_config.font_choice.semibold();
    let mono_font = crate::design::fonts::FONT_FIRA_REGULAR;

    if passport.aspects.is_empty() && app.detail_pool.is_empty() {
        return container(
            text(t.pick_aspects_hint)
                .size(13.5)
                .font(ui_font)
                .color(pal.txt_secondary),
        )
        .padding([12, 4])
        .into();
    }

    let focused_key = app.focused_question_key.as_deref();
    let mut col = column![].spacing(8).width(Length::Fill);
    let mut shown_t2_header = false;
    let mut shown_t3_header = false;

    for (idx, q) in app.detail_pool.iter().enumerate() {
        if q.tier == 2 && !shown_t2_header && !q.is_preserved_history {
            shown_t2_header = true;
            col = col.push(
                text(t.header_deep_level)
                    .size(10)
                    .font(mono_font)
                    .color(pal.txt_dim),
            );
        } else if q.tier == 3 && !shown_t3_header {
            shown_t3_header = true;
            col = col.push(
                text(t.header_cards_drawn)
                    .size(10)
                    .font(mono_font)
                    .color(pal.amber),
            );
        }

        let is_focused = focused_key == Some(q.question_key.as_str());
        let accent = parse_hex_color(Some(&q.aspect_color_hex));
        let current_text = draft_or_saved(app, q);
        let is_answered = !current_text.trim().is_empty();
        let aspect_lbl = t.aspect_title(&q.aspect_key, &q.aspect_title);

        if is_focused {
            let p_ed = pal.clone();
            let depth = evaluate_answer_depth(q, current_text);
            let challenger_good = depth.is_clear;
            let challenger_col = if challenger_good {
                pal.emerald
            } else {
                Color::from_rgb(0.86, 0.72, 0.42)
            };

            let tier_badge = if q.tier == 1 {
                t.tier_core
            } else if q.tier == 3 {
                t.tier_card
            } else if q.is_preserved_history {
                t.tier_preserved
            } else {
                t.tier_deep
            };

            let focus_card = container(
                column![
                    row![
                        text("●").size(9).color(accent),
                        text(&q.passport_label)
                            .size(13)
                            .font(ui_semibold)
                            .color(accent),
                        text(format!("· {aspect_lbl} · {tier_badge}"))
                            .size(11.5)
                            .font(ui_font)
                            .color(pal.txt_dim),
                        Space::new().width(Length::Fill),
                        text(format!("{}/{}", idx + 1, app.detail_pool.len()))
                            .size(11)
                            .font(mono_font)
                            .color(pal.txt_dim),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                    text(&q.prompt)
                        .size(15.5)
                        .font(ui_semibold)
                        .color(pal.txt_primary),
                    text_editor(&app.focus_editor)
                        .placeholder(&q.placeholder)
                        .on_action(Message::FocusEditorAction)
                        .font(ui_font)
                        .size(14)
                        .padding(12)
                        .height(Length::Fixed(116.0))
                        .style(move |_t, s| p_ed.editor_style(s)),
                    row![
                        text(if challenger_good { "✓" } else { "↳" })
                            .size(13)
                            .font(ui_semibold)
                            .color(challenger_col),
                        text(depth.message)
                            .size(12.5)
                            .font(ui_font)
                            .color(if challenger_good {
                                pal.emerald
                            } else {
                                pal.txt_secondary
                            }),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Start),
                    row![
                        text(if app.pending_answer_save.is_some() {
                            t.saving_live
                        } else {
                            t.autosaved_live
                        })
                        .size(11)
                        .font(ui_font)
                        .color(if app.pending_answer_save.is_some() {
                            pal.gold
                        } else {
                            pal.txt_dim
                        }),
                        Space::new().width(Length::Fill),
                        ui::primary_btn(
                            pal,
                            row![
                                text(if idx + 1 < app.detail_pool.len() {
                                    t.btn_next
                                } else {
                                    t.btn_to_analogues
                                })
                                .size(12.5)
                                .font(ui_semibold),
                                text("→").size(12.5).font(ui_semibold),
                            ]
                            .spacing(5)
                            .align_y(Alignment::Center),
                            [7, 14],
                            Message::FocusNextQuestion,
                        ),
                    ]
                    .align_y(Alignment::Center),
                ]
                .spacing(11),
            )
            .width(Length::Fill)
            .padding(18)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.068, 0.078, 0.118, 0.92))),
                border: Border {
                    color: Color { a: 0.42, ..accent },
                    width: 1.0,
                    radius: 12.0.into(),
                },
                ..Default::default()
            });

            col = col.push(focus_card);
        } else {
            let preview = single_line_preview(current_text, 78);
            let row_content = if is_answered {
                row![
                    text("✓").size(12).font(ui_semibold).color(pal.emerald),
                    text(&q.passport_label)
                        .size(13)
                        .font(ui_semibold)
                        .color(pal.txt_primary),
                    text("—").size(12).color(pal.txt_dim),
                    text(preview)
                        .size(12.5)
                        .font(ui_font)
                        .color(pal.txt_secondary)
                        .width(Length::Fill),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
            } else {
                row![
                    text("○").size(11).color(Color { a: 0.65, ..accent }),
                    text(&q.passport_label)
                        .size(13)
                        .font(ui_font)
                        .color(pal.txt_secondary),
                    text(format!("· {aspect_lbl}"))
                        .size(11)
                        .font(ui_font)
                        .color(pal.txt_dim),
                    Space::new().width(Length::Fill),
                    text(if q.tier == 3 {
                        t.card_word
                    } else if q.tier == 2 {
                        t.deeper_word
                    } else {
                        t.fog_word
                    })
                    .size(10.5)
                    .font(mono_font)
                    .color(pal.txt_dim),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
            };

            col = col.push(
                ui::ghost_btn(
                    pal,
                    row_content,
                    [8, 12],
                    Message::FocusQuestion(q.question_key.clone()),
                )
                .width(Length::Fill),
            );
        }
    }

    let cards_total = app.detail_cards.len();
    if cards_total > 0 {
        let cards_done = app
            .detail_cards
            .iter()
            .filter(|c| !c.answer_text.trim().is_empty())
            .count();
        let amber = pal.amber;

        col = col.push(
            container(
                row![
                    column![
                        text(format!("{} ({cards_done}/{cards_total})", t.deck_title))
                            .size(12)
                            .font(ui_semibold)
                            .color(amber),
                        text(t.deck_hint)
                            .size(11)
                            .font(ui_font)
                            .color(pal.txt_dim),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    ui::ghost_btn(
                        pal,
                        text(t.deck_stress).size(11).font(ui_font),
                        [5, 9],
                        Message::DrawChallengeCard(Some("stress".into())),
                    ),
                    ui::ghost_btn(
                        pal,
                        text(t.deck_tech).size(11).font(ui_font),
                        [5, 9],
                        Message::DrawChallengeCard(Some("tech".into())),
                    ),
                    ui::ghost_btn(
                        pal,
                        text(t.deck_turn).size(11).font(ui_font),
                        [5, 9],
                        Message::DrawChallengeCard(Some("turn".into())),
                    ),
                    ui::secondary_btn(
                        pal,
                        text(t.deck_draw).size(11.5).font(ui_semibold),
                        [5, 11],
                        Message::DrawChallengeCard(None),
                    ),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding([9, 12])
            .style(move |_| container::Style {
                background: Some(Background::Color(Color { a: 0.06, ..amber })),
                border: Border {
                    color: Color { a: 0.24, ..amber },
                    width: 1.0,
                    radius: 10.0.into(),
                },
                ..Default::default()
            }),
        );
    }

    col.into()
}

pub(super) fn aspect_picker_panel<'a>(
    app: &'a App,
    passport: &'a IdeaPassportView,
) -> Element<'a, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();
    let ui_semibold = app.ui_config.font_choice.semibold();
    let p_panel = pal.clone();

    let selected_keys: Vec<&str> = passport.aspects.iter().map(|a| a.key.as_str()).collect();

    let mut grid = column![].spacing(8).width(Length::Fill);
    for chunk in app.all_aspects.chunks(2) {
        let mut r = row![].spacing(8).width(Length::Fill);
        for a in chunk {
            let is_sel = selected_keys.contains(&a.key.as_str());
            let is_primary = selected_keys.first().copied() == Some(a.key.as_str());
            let col = parse_hex_color(Some(&a.color_hex));
            let key = a.key.clone();
            let p_btn = pal.clone();
            let title_lbl = t.aspect_title(&a.key, &a.title);

            let badge = if is_primary {
                t.aspect_primary
            } else if is_sel {
                t.aspect_selected
            } else {
                ""
            };

            let card_body = column![
                row![
                    text("●").size(9).color(col),
                    text(title_lbl)
                        .size(13)
                        .font(ui_semibold)
                        .color(pal.txt_primary),
                    Space::new().width(Length::Fill),
                    text(badge).size(10.5).font(ui_semibold).color(col),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                text(&a.hint)
                    .size(12)
                    .font(ui_font)
                    .color(pal.txt_secondary),
                if !a.anchor_example.is_empty() {
                    text(&a.anchor_example)
                        .size(11)
                        .font(ui_font)
                        .color(pal.txt_dim)
                } else {
                    text("").size(1)
                },
            ]
            .spacing(4)
            .width(Length::Fill);

            r = r.push(
                button(card_body)
                    .width(Length::Fill)
                    .padding([10, 12])
                    .style(move |_t, s| {
                        if is_sel {
                            container_btn_selected(col, s)
                        } else {
                            p_btn.secondary_btn_style(s)
                        }
                    })
                    .on_press(Message::ToggleProjectAspect(key)),
            );
        }
        if chunk.len() == 1 {
            r = r.push(Space::new().width(Length::Fill));
        }
        grid = grid.push(r);
    }

    container(
        column![
            row![
                column![
                    text(t.aspect_picker_title)
                        .size(14)
                        .font(ui_semibold)
                        .color(pal.gold),
                    text(t.aspect_picker_sub)
                        .size(12)
                        .font(ui_font)
                        .color(pal.txt_secondary),
                ]
                .spacing(2)
                .width(Length::Fill),
                ui::secondary_btn(
                    pal,
                    text(t.btn_library).size(11.5).font(ui_font),
                    [5, 10],
                    Message::OpenAspectLibraryModal,
                ),
            ]
            .align_y(Alignment::Center)
            .spacing(8),
            grid,
        ]
        .spacing(10),
    )
    .width(Length::Fill)
    .padding(14)
    .style(move |_| p_panel.panel_style())
    .into()
}

fn container_btn_selected(col: Color, status: button::Status) -> button::Style {
    let alpha = match status {
        button::Status::Hovered => 0.22,
        button::Status::Pressed => 0.26,
        _ => 0.14,
    };
    button::Style {
        background: Some(Background::Color(Color { a: alpha, ..col })),
        text_color: Color::WHITE,
        border: Border {
            color: Color { a: 0.72, ..col },
            width: 1.2,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}
