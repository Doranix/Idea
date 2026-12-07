use iced::widget::{Space, column, container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length};
use pm_core::IdeaPassportView;

use crate::design::{icons, ui_kit as ui};
use crate::message::Message;
use crate::state::App;
use crate::view::bubble::bricks_panel;

/// Section III: Dilemma Laboratory ("A vs B?")
pub(super) fn dilemmas_section<'a>(
    app: &'a App,
    passport: &'a IdeaPassportView,
) -> Element<'a, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();
    let ui_semibold = app.ui_config.font_choice.semibold();

    let mut col = column![
        row![
            column![
                text(t.dilemmas_title)
                    .size(14)
                    .font(ui_semibold)
                    .color(pal.txt_primary),
                text(t.dilemmas_sub)
                    .size(12)
                    .font(ui_font)
                    .color(pal.txt_secondary),
            ]
            .spacing(2)
            .width(Length::Fill),
            ui::primary_btn(
                pal,
                text(t.btn_new_dilemma).size(12).font(ui_semibold),
                [7, 14],
                Message::OpenCreateDilemmaModal,
            ),
        ]
        .align_y(Alignment::Center)
        .spacing(10),
    ]
    .spacing(12)
    .width(Length::Fill);

    if passport.open_dilemmas.is_empty() && passport.resolved_dilemmas.is_empty() {
        col = col.push(
            text(t.dilemmas_empty)
                .size(13)
                .font(ui_font)
                .color(pal.txt_dim),
        );
    }

    if !app.detail_bricks.dilemmas.is_empty() {
        let items: Vec<(String, Message)> = app
            .detail_bricks
            .dilemmas
            .iter()
            .enumerate()
            .map(|(i, d)| (format!("+ {}", d.question), Message::ApplyBrickDilemma(i)))
            .collect();
        col = col.push(bricks_panel(app, t.bricks_dilemmas_title, items));
    }

    for d in &passport.open_dilemmas {
        let mut opts = column![].spacing(7).width(Length::Fill);
        for opt in &d.options {
            opts = opts.push(
                container(
                    row![
                        column![
                            text(&opt.label)
                                .size(13)
                                .font(ui_semibold)
                                .color(pal.txt_primary),
                            if !opt.pros.is_empty() {
                                text(format!("+ {}", opt.pros))
                                    .size(12)
                                    .font(ui_font)
                                    .color(pal.emerald)
                            } else {
                                text("").size(1)
                            },
                            if !opt.cost.is_empty() {
                                text(format!("− {}", opt.cost))
                                    .size(12)
                                    .font(ui_font)
                                    .color(pal.crimson)
                            } else {
                                text("").size(1)
                            },
                        ]
                        .spacing(3)
                        .width(Length::Fill),
                        ui::primary_btn(
                            pal,
                            text(t.btn_choose).size(11.5).font(ui_semibold),
                            [6, 12],
                            Message::OpenResolveDilemmaModal(
                                d.id,
                                opt.id.clone(),
                                opt.label.clone(),
                            ),
                        ),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .padding([9, 12])
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.055, 0.065, 0.10, 0.80))),
                    border: Border {
                        color: Color::from_rgba(1.0, 1.0, 1.0, 0.07),
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..Default::default()
                }),
            );
        }

        let amber = pal.amber;
        col = col.push(
            container(
                column![
                    row![
                        text(t.open_dilemma_badge)
                            .size(10.5)
                            .font(ui_semibold)
                            .color(amber),
                        Space::new().width(Length::Fill),
                        ui::ghost_btn(
                            pal,
                            icons::icon(icons::TRASH, 12.0, pal.txt_dim),
                            [3, 6],
                            Message::DeleteDilemma(d.id),
                        ),
                    ]
                    .align_y(Alignment::Center),
                    text(&d.question)
                        .size(14.5)
                        .font(ui_semibold)
                        .color(pal.txt_primary),
                    opts,
                ]
                .spacing(9),
            )
            .width(Length::Fill)
            .padding(14)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.90, 0.65, 0.25, 0.07))),
                border: Border {
                    color: Color { a: 0.40, ..amber },
                    width: 1.0,
                    radius: 10.0.into(),
                },
                ..Default::default()
            }),
        );
    }

    for d in &passport.resolved_dilemmas {
        col = col.push(
            container(
                column![
                    row![
                        text("✓").size(12).font(ui_semibold).color(pal.emerald),
                        text(format!("{} → {}", d.question, d.chosen_option))
                            .size(13)
                            .font(ui_semibold)
                            .color(pal.txt_primary)
                            .width(Length::Fill),
                        ui::ghost_btn(
                            pal,
                            text(t.btn_change).size(11).font(ui_font),
                            [3, 8],
                            Message::ReopenDilemma(d.id),
                        ),
                        ui::ghost_btn(
                            pal,
                            icons::icon(icons::TRASH, 12.0, pal.txt_dim),
                            [3, 6],
                            Message::DeleteDilemma(d.id),
                        ),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                    if !d.rationale.is_empty() {
                        text(format!("{} {}", t.why_prefix, d.rationale))
                            .size(12)
                            .font(ui_font)
                            .color(pal.txt_secondary)
                    } else {
                        text("").size(1)
                    },
                ]
                .spacing(4),
            )
            .width(Length::Fill)
            .padding([10, 12])
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.055, 0.065, 0.10, 0.60))),
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.06),
                    width: 1.0,
                    radius: 9.0.into(),
                },
                ..Default::default()
            }),
        );
    }

    col.into()
}
