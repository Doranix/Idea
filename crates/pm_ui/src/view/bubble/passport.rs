use iced::widget::{Space, checkbox, column, container, row, text};
use iced::{Alignment, Color, Element, Length, Padding};
use pm_core::{ContourBucket, IdeaPassportView, NodeType};

use crate::design::ui_kit as ui;
use crate::message::Message;
use crate::space::parse_hex_color;
use crate::state::App;
use crate::view::bubble::draft_or_saved;

/// Right Column: Live 6-Block Idea Passport crystallizing in real time as you type.
pub(super) fn live_passport_column<'a>(
    app: &'a App,
    passport: &'a IdeaPassportView,
) -> Element<'a, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();
    let ui_semibold = app.ui_config.font_choice.semibold();
    let mono_font = crate::design::fonts::FONT_FIRA_REGULAR;
    let accent = parse_hex_color(passport.aspects.first().map(|a| a.color_hex.as_str()));
    let c = &passport.clarity;

    let live_t1_total = app.detail_pool.iter().filter(|q| q.tier == 1).count();
    let live_t1_done = app
        .detail_pool
        .iter()
        .filter(|q| q.tier == 1 && !draft_or_saved(app, q).trim().is_empty())
        .count();

    let dot = |col: Color, txt: String| -> Element<'a, Message> {
        row![
            text("●").size(8).color(col),
            text(txt).size(11).font(mono_font).color(pal.txt_secondary),
        ]
        .spacing(5)
        .align_y(Alignment::Center)
        .into()
    };

    let core_col = if live_t1_total > 0 && live_t1_done >= live_t1_total {
        pal.emerald
    } else if live_t1_done > 0 {
        pal.amber
    } else {
        pal.txt_dim
    };

    // Block 1: Live Passport Header + Clarity Radar
    let block1 = column![
        row![
            text(t.passport_hdr).size(11).font(mono_font).color(pal.gold),
            Space::new().width(Length::Fill),
            text(format!("{}: {}", t.nerves_lbl, passport.nerve_power))
                .size(10.5)
                .font(mono_font)
                .color(accent),
        ]
        .align_y(Alignment::Center),
        row![
            dot(core_col, format!("{} {live_t1_done}/{live_t1_total}", t.radar_core)),
            dot(
                if c.capabilities_count > 0 {
                    pal.emerald
                } else {
                    pal.txt_dim
                },
                format!("{}: {}", t.radar_cap, c.capabilities_count),
            ),
            dot(
                if c.open_dilemmas_count > 0 {
                    pal.amber
                } else if c.resolved_dilemmas_count > 0 {
                    pal.emerald
                } else {
                    pal.txt_dim
                },
                if c.open_dilemmas_count > 0 {
                    format!("{}: {}", t.radar_dilemmas, c.open_dilemmas_count)
                } else {
                    format!("{}: {}", t.radar_decisions, c.resolved_dilemmas_count)
                },
            ),
            dot(
                if c.active_steps_total > 0 && c.active_steps_done == c.active_steps_total {
                    pal.emerald
                } else if c.active_steps_total > 0 {
                    pal.gold
                } else {
                    pal.txt_dim
                },
                format!(
                    "{}: {}/{}",
                    t.radar_steps, c.active_steps_done, c.active_steps_total
                ),
            ),
        ]
        .spacing(12),
    ]
    .spacing(8);

    // Block 2: Core Anchors
    let mut core_col_ui = column![text(t.block_core).size(10.5).font(mono_font).color(accent)]
        .spacing(7)
        .width(Length::Fill);

    if app.detail_pool.is_empty() {
        core_col_ui = core_col_ui.push(
            text(t.block_core_empty)
                .size(12.5)
                .font(ui_font)
                .color(pal.txt_dim),
        );
    } else {
        for q in &app.detail_pool {
            let val = draft_or_saved(app, q).trim();
            if val.is_empty() && q.tier > 1 {
                continue;
            }
            let item_col = if val.is_empty() {
                column![
                    text(&q.passport_label)
                        .size(11.5)
                        .font(ui_semibold)
                        .color(pal.txt_dim),
                    text(t.still_fog)
                        .size(12)
                        .font(ui_font)
                        .color(Color::from_rgba(0.60, 0.63, 0.74, 0.45)),
                ]
                .spacing(1)
            } else {
                column![
                    text(&q.passport_label)
                        .size(11.5)
                        .font(ui_semibold)
                        .color(accent),
                    text(val)
                        .size(13)
                        .font(ui_font)
                        .color(pal.txt_primary),
                ]
                .spacing(2)
            };

            core_col_ui = core_col_ui.push(
                ui::ghost_btn(
                    pal,
                    item_col,
                    [4, 6],
                    Message::FocusQuestion(q.question_key.clone()),
                )
                .width(Length::Fill),
            );
        }
    }

    // Block 3: Capability Contour
    let mut contour_col = column![
        text(t.block_contour)
            .size(10.5)
            .font(mono_font)
            .color(pal.gold),
    ]
    .spacing(6)
    .width(Length::Fill);

    let mut edge_lines: Vec<String> = passport.edges.iter().map(|e| e.text.clone()).collect();
    for an in &passport.analogues {
        if !an.my_edge.is_empty() {
            edge_lines.push(format!("{}: {}", an.name, an.my_edge));
        }
    }

    if passport.capabilities.is_empty() && passport.taboos.is_empty() && edge_lines.is_empty() {
        contour_col = contour_col.push(
            text(t.block_contour_empty)
                .size(12)
                .font(ui_font)
                .color(pal.txt_dim),
        );
    } else {
        if !passport.capabilities.is_empty() {
            let now_caps: Vec<_> = passport
                .capabilities
                .iter()
                .filter(|c| c.bucket == ContourBucket::ActiveTurn)
                .collect();
            let future_caps: Vec<_> = passport
                .capabilities
                .iter()
                .filter(|c| c.bucket == ContourBucket::Future)
                .collect();

            if !now_caps.is_empty() {
                contour_col = contour_col.push(
                    text(t.cap_now_lbl)
                        .size(11.5)
                        .font(ui_semibold)
                        .color(pal.emerald),
                );
                for item in now_caps {
                    let (prefix, col) = if item.linked_step_completed {
                        ("✓", pal.emerald)
                    } else {
                        ("•", pal.txt_primary)
                    };
                    contour_col = contour_col.push(
                        text(format!("{prefix} {}", item.text))
                            .size(12.5)
                            .font(ui_font)
                            .color(col),
                    );
                }
            }
            if !future_caps.is_empty() {
                contour_col = contour_col.push(
                    text(t.cap_future_lbl)
                        .size(11)
                        .font(ui_semibold)
                        .color(pal.txt_dim),
                );
                for item in future_caps {
                    contour_col = contour_col.push(
                        text(format!("◦ {}", item.text))
                            .size(12)
                            .font(ui_font)
                            .color(pal.txt_secondary),
                    );
                }
            }
        }
        if !passport.taboos.is_empty() {
            contour_col = contour_col.push(
                text(t.contour_taboo)
                    .size(11.5)
                    .font(ui_semibold)
                    .color(pal.crimson),
            );
            for item in &passport.taboos {
                contour_col = contour_col.push(
                    text(format!("• {}", item.text))
                        .size(12.5)
                        .font(ui_font)
                        .color(pal.txt_secondary),
                );
            }
        }
        if !edge_lines.is_empty() {
            contour_col = contour_col.push(
                text(t.contour_edge)
                    .size(11.5)
                    .font(ui_semibold)
                    .color(pal.gold),
            );
            for line in edge_lines {
                contour_col = contour_col.push(
                    text(format!("★ {line}"))
                        .size(12.5)
                        .font(ui_font)
                        .color(pal.txt_primary),
                );
            }
        }
    }

    // Block 4: Decisions & Open Dilemmas
    let mut dec_col = column![
        text(t.block_decisions)
            .size(10.5)
            .font(mono_font)
            .color(pal.gold),
    ]
    .spacing(6)
    .width(Length::Fill);

    if passport.resolved_dilemmas.is_empty() && passport.open_dilemmas.is_empty() {
        dec_col = dec_col.push(
            text(t.block_decisions_empty)
                .size(12)
                .font(ui_font)
                .color(pal.txt_dim),
        );
    } else {
        for d in &passport.resolved_dilemmas {
            dec_col = dec_col.push(
                column![
                    text(format!("✓ {} → {}", d.question, d.chosen_option))
                        .size(12.5)
                        .font(ui_semibold)
                        .color(pal.txt_primary),
                    if !d.rationale.is_empty() {
                        text(&d.rationale)
                            .size(11.5)
                            .font(ui_font)
                            .color(pal.txt_secondary)
                    } else {
                        text("").size(1)
                    },
                ]
                .spacing(1),
            );
        }
        for d in &passport.open_dilemmas {
            dec_col = dec_col.push(
                text(format!("⚠ {} {}", t.open_dilemma_line, d.question))
                    .size(12.5)
                    .font(ui_semibold)
                    .color(pal.amber),
            );
        }
    }

    // Block 5: Active Turn Tree (Goals + Live Checkboxes)
    let mut turn_col = column![
        text(format!(
            "{} {} · {}",
            t.block_active_turn,
            passport.active_turn.turn_number,
            passport.active_turn.title.to_uppercase()
        ))
        .size(10.5)
        .font(mono_font)
        .color(pal.emerald),
    ]
    .spacing(6)
    .width(Length::Fill);

    if !passport.active_turn.goal.is_empty() {
        turn_col = turn_col.push(
            text(&passport.active_turn.goal)
                .size(12.5)
                .font(ui_semibold)
                .color(pal.txt_primary),
        );
    }

    if passport.active_turn_tree.is_empty() {
        turn_col = turn_col.push(
            text(t.steps_not_split)
                .size(12)
                .font(ui_font)
                .color(pal.txt_dim),
        );
    } else {
        for tree_row in &passport.active_turn_tree {
            let indent = (tree_row.depth as f32) * 16.0;
            let nid = tree_row.node.id;
            match tree_row.node.node_type {
                NodeType::Milestone => {
                    let all_done = tree_row.progress.total > 0
                        && tree_row.progress.completed == tree_row.progress.total;
                    turn_col = turn_col.push(
                        container(
                            row![
                                text("◆")
                                    .size(10)
                                    .color(if all_done { pal.emerald } else { pal.gold }),
                                text(&tree_row.node.title)
                                    .size(12.5)
                                    .font(ui_semibold)
                                    .color(if all_done {
                                        pal.emerald
                                    } else {
                                        pal.txt_primary
                                    })
                                    .width(Length::Fill),
                                text(format!(
                                    "{}/{}",
                                    tree_row.progress.completed, tree_row.progress.total
                                ))
                                .size(10.5)
                                .font(mono_font)
                                .color(if all_done { pal.emerald } else { pal.txt_dim }),
                            ]
                            .spacing(5)
                            .align_y(Alignment::Center),
                        )
                        .width(Length::Fill)
                        .padding(Padding {
                            top: 3.0,
                            right: 0.0,
                            bottom: 1.0,
                            left: indent,
                        }),
                    );
                }
                _ => {
                    let p_cb = pal.clone();
                    let is_focus = passport.active_turn.focus_step_id == Some(nid)
                        && !tree_row.node.is_completed;
                    let label = if is_focus {
                        format!("★ {}", tree_row.node.title)
                    } else {
                        tree_row.node.title.clone()
                    };
                    turn_col = turn_col.push(
                        container(
                            checkbox(tree_row.node.is_completed)
                                .label(label)
                                .on_toggle(move |v| Message::ToggleStepCompleted(nid, v))
                                .font(if is_focus { ui_semibold } else { ui_font })
                                .size(15)
                                .text_size(12.5)
                                .style(move |_t, st| p_cb.checkbox_style(st)),
                        )
                        .width(Length::Fill)
                        .padding(Padding {
                            top: 0.0,
                            right: 0.0,
                            bottom: 0.0,
                            left: indent,
                        }),
                    );
                }
            }
        }
    }

    // Block 6: Chronicle
    let mut chron_col = column![
        row![
            text(format!("{} ({})", t.block_chronicle, passport.completed_turns.len()))
                .size(10.5)
                .font(mono_font)
                .color(pal.txt_dim),
            Space::new().width(Length::Fill),
            if !passport.completed_turns.is_empty() {
                Element::from(ui::ghost_btn(
                    pal,
                    text(if app.chronicle_expanded {
                        t.hide_arrow
                    } else {
                        t.show_arrow
                    })
                    .size(11)
                    .font(ui_font)
                    .color(pal.gold),
                    [2, 6],
                    Message::ToggleChronicleExpanded,
                ))
            } else {
                text(t.turn1_ongoing)
                    .size(11)
                    .font(ui_font)
                    .color(pal.txt_dim)
                    .into()
            },
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(6)
    .width(Length::Fill);

    if app.chronicle_expanded {
        for ch in &passport.completed_turns {
            let note = if ch.turn.summary.is_empty() {
                t.alive_word.to_string()
            } else {
                ch.turn.summary.clone()
            };
            let ver = if ch.turn.version_tag.trim().is_empty() {
                String::new()
            } else {
                format!(" [{}]", ch.turn.version_tag.trim())
            };
            chron_col = chron_col.push(
                text(format!(
                    "• {}{}{ver} ({}): {} ({}/{} {})",
                    t.turn_short,
                    ch.turn.turn_number,
                    ch.turn.title,
                    note,
                    ch.steps_done,
                    ch.steps_total,
                    t.steps_genitive
                ))
                .size(12)
                .font(ui_font)
                .color(pal.txt_secondary),
            );
        }
    }

    column![
        block1,
        ui::h_rule(pal),
        core_col_ui,
        ui::h_rule(pal),
        contour_col,
        ui::h_rule(pal),
        dec_col,
        ui::h_rule(pal),
        turn_col,
        ui::h_rule(pal),
        chron_col,
    ]
    .spacing(14)
    .width(Length::Fill)
    .into()
}
