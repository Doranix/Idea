use iced::widget::{Space, column, container, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length};
use pm_core::{ContourBucket, ContourItem, ContourKind, IdeaPassportView};

use crate::design::{icons, ui_kit as ui};
use crate::message::Message;
use crate::state::App;
use crate::view::bubble::bricks_panel;

/// Section II: Analogue Dissection + Capability Contour (ActiveTurn / Future + 1-click -> Step)
pub(super) fn analogues_and_contour_section<'a>(
    app: &'a App,
    passport: &'a IdeaPassportView,
) -> Element<'a, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();
    let ui_semibold = app.ui_config.font_choice.semibold();

    let analogue_form = container(
        column![
            text(t.analogues_title)
                .size(13.5)
                .font(ui_semibold)
                .color(pal.txt_primary),
            row![
                ui::input(
                    pal,
                    t.analogue_name_ph,
                    &app.analogue_name,
                    ui_font,
                    13.0,
                    [8, 10],
                    Message::AnalogueNameChanged,
                )
                .width(Length::FillPortion(2)),
                ui::input(
                    pal,
                    t.analogue_take_ph,
                    &app.analogue_take,
                    ui_font,
                    13.0,
                    [8, 10],
                    Message::AnalogueTakeChanged,
                )
                .width(Length::FillPortion(3)),
            ]
            .spacing(8),
            row![
                ui::input(
                    pal,
                    t.analogue_reject_ph,
                    &app.analogue_reject,
                    ui_font,
                    13.0,
                    [8, 10],
                    Message::AnalogueRejectChanged,
                )
                .width(Length::Fill),
                ui::input(
                    pal,
                    t.analogue_edge_ph,
                    &app.analogue_edge,
                    ui_font,
                    13.0,
                    [8, 10],
                    Message::AnalogueEdgeChanged,
                )
                .on_submit(Message::SubmitAnalogue)
                .width(Length::Fill),
            ]
            .spacing(8),
            row![
                Space::new().width(Length::Fill),
                ui::primary_btn(
                    pal,
                    text(t.btn_add_analogue).size(12).font(ui_semibold),
                    [7, 14],
                    Message::SubmitAnalogue,
                ),
            ],
        ]
        .spacing(8),
    )
    .width(Length::Fill)
    .padding(14)
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgba(0.06, 0.07, 0.11, 0.72))),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.08),
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    });

    let mut analogues_col = column![].spacing(8).width(Length::Fill);
    for an in &passport.analogues {
        let mut lines = column![
            row![
                text(&an.name)
                    .size(13.5)
                    .font(ui_semibold)
                    .color(pal.txt_primary),
                Space::new().width(Length::Fill),
                ui::ghost_btn(
                    pal,
                    icons::icon(icons::TRASH, 12.0, pal.txt_dim),
                    [3, 6],
                    Message::DeleteAnalogue(an.id),
                ),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(5);

        if !an.take_good.is_empty() {
            lines = lines.push(
                row![
                    text(format!("+ {}", an.take_good))
                        .size(12.5)
                        .font(ui_font)
                        .color(pal.emerald)
                        .width(Length::Fill),
                    ui::secondary_btn(
                        pal,
                        text(t.to_cap).size(11).font(ui_semibold),
                        [3, 8],
                        Message::PromoteAnalogueToContour(
                            an.id,
                            ContourKind::Capability,
                            an.take_good.clone(),
                        ),
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        if !an.reject_bad.is_empty() {
            lines = lines.push(
                row![
                    text(format!("− {}", an.reject_bad))
                        .size(12.5)
                        .font(ui_font)
                        .color(pal.crimson)
                        .width(Length::Fill),
                    ui::secondary_btn(
                        pal,
                        text(t.to_taboo).size(11).font(ui_semibold),
                        [3, 8],
                        Message::PromoteAnalogueToContour(
                            an.id,
                            ContourKind::Taboo,
                            an.reject_bad.clone(),
                        ),
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }
        if !an.my_edge.is_empty() {
            lines = lines.push(
                row![
                    text(format!("★ {}", an.my_edge))
                        .size(12.5)
                        .font(ui_font)
                        .color(pal.gold)
                        .width(Length::Fill),
                    ui::secondary_btn(
                        pal,
                        text(t.to_edge).size(11).font(ui_semibold),
                        [3, 8],
                        Message::PromoteAnalogueToContour(
                            an.id,
                            ContourKind::Edge,
                            an.my_edge.clone(),
                        ),
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            );
        }

        analogues_col = analogues_col.push(
            container(lines)
                .width(Length::Fill)
                .padding([10, 12])
                .style(|_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(0.055, 0.065, 0.10, 0.72))),
                    border: Border {
                        color: Color::from_rgba(1.0, 1.0, 1.0, 0.07),
                        width: 1.0,
                        radius: 9.0.into(),
                    },
                    ..Default::default()
                }),
        );
    }

    let contour_sections = column![
        contour_block(
            app,
            t.contour_cap,
            pal.emerald,
            ContourKind::Capability,
            &passport.capabilities,
            &app.capability_draft,
            Message::CapabilityDraftChanged,
            true,
        ),
        contour_block(
            app,
            t.contour_taboo,
            pal.crimson,
            ContourKind::Taboo,
            &passport.taboos,
            &app.taboo_draft,
            Message::TabooDraftChanged,
            false,
        ),
        contour_block(
            app,
            t.contour_edge,
            pal.gold,
            ContourKind::Edge,
            &passport.edges,
            &app.edge_draft,
            Message::EdgeDraftChanged,
            false,
        ),
    ]
    .spacing(12)
    .width(Length::Fill);

    let mut body = column![analogue_form, analogues_col, contour_sections]
        .spacing(14)
        .width(Length::Fill);

    if !app.detail_bricks.capabilities.is_empty() || !app.detail_bricks.taboos.is_empty() {
        let mut items: Vec<(String, Message)> = Vec::new();
        for cap in &app.detail_bricks.capabilities {
            items.push((
                format!("+ {}: {cap}", t.radar_cap),
                Message::ApplyBrickContour(ContourKind::Capability, cap.clone()),
            ));
        }
        for tab in &app.detail_bricks.taboos {
            items.push((
                format!("+ − {tab}"),
                Message::ApplyBrickContour(ContourKind::Taboo, tab.clone()),
            ));
        }
        body = body.push(bricks_panel(app, t.bricks_contour_title, items));
    }

    body.into()
}

#[allow(clippy::too_many_arguments)]
fn contour_block<'a>(
    app: &'a App,
    heading: &'static str,
    accent: Color,
    kind: ContourKind,
    items: &'a [ContourItem],
    draft: &'a str,
    on_input: fn(String) -> Message,
    allow_step_convert: bool,
) -> Element<'a, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();
    let ui_semibold = app.ui_config.font_choice.semibold();

    let render_item = |item: &'a ContourItem| -> Element<'a, Message> {
        let is_future = allow_step_convert && item.bucket == ContourBucket::Future;
        let is_done = allow_step_convert && item.linked_step_completed;
        let (bullet, bullet_col, txt_col) = if is_done {
            ("✓", pal.emerald, pal.emerald)
        } else if is_future {
            ("◦", pal.txt_dim, pal.txt_secondary)
        } else {
            ("•", accent, pal.txt_primary)
        };

        let mut r = row![
            text(bullet).size(13).font(ui_semibold).color(bullet_col),
            text(&item.text)
                .size(13)
                .font(ui_font)
                .color(txt_col)
                .width(Length::Fill),
        ]
        .spacing(7)
        .align_y(Alignment::Center);

        if allow_step_convert {
            let (bucket_lbl, next_bucket) = match item.bucket {
                ContourBucket::ActiveTurn => (t.bucket_to_future, ContourBucket::Future),
                ContourBucket::Future => (t.bucket_to_now, ContourBucket::ActiveTurn),
            };
            r = r.push(ui::ghost_btn(
                pal,
                text(bucket_lbl).size(10.5).font(ui_font).color(if is_future {
                    pal.gold
                } else {
                    pal.txt_dim
                }),
                [3, 7],
                Message::SetContourBucket(item.id, next_bucket),
            ));

            if !is_future {
                let (lbl, lbl_col) = if is_done {
                    (t.step_done_badge, pal.emerald)
                } else if item.linked_step_id.is_some() {
                    (t.step_linked_badge, pal.emerald)
                } else {
                    (t.step_convert_btn, pal.gold)
                };
                r = r.push(ui::ghost_btn(
                    pal,
                    text(lbl).size(11).font(ui_semibold).color(lbl_col),
                    [3, 7],
                    Message::ConvertCapabilityToStep(item.id),
                ));
            }
        }

        r.push(ui::ghost_btn(
            pal,
            icons::icon(icons::CLOSE, 10.5, pal.txt_dim),
            [3, 5],
            Message::DeleteContourItem(item.id),
        ))
        .into()
    };

    let mut list = column![].spacing(5).width(Length::Fill);
    if allow_step_convert {
        for item in items.iter().filter(|i| i.bucket == ContourBucket::ActiveTurn) {
            list = list.push(render_item(item));
        }
        let future: Vec<_> = items
            .iter()
            .filter(|i| i.bucket == ContourBucket::Future)
            .collect();
        if !future.is_empty() {
            list = list.push(
                text(t.contour_future_sub)
                    .size(11)
                    .font(ui_semibold)
                    .color(pal.txt_dim),
            );
            for item in future {
                list = list.push(render_item(item));
            }
        }
    } else {
        for item in items {
            list = list.push(render_item(item));
        }
    }

    column![
        text(heading).size(13).font(ui_semibold).color(accent),
        list,
        row![
            ui::input(pal, t.add_item_ph, draft, ui_font, 12.5, [7, 10], on_input)
                .on_submit(Message::SubmitContourItem(kind))
                .width(Length::Fill),
            ui::secondary_btn(
                pal,
                icons::icon(icons::PLUS, 12.5, pal.txt_primary),
                [7, 10],
                Message::SubmitContourItem(kind),
            ),
        ]
        .spacing(6),
    ]
    .spacing(7)
    .width(Length::Fill)
    .into()
}
