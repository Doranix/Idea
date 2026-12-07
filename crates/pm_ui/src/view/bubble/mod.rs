mod analogues;
mod dialog;
mod dilemmas;
mod passport;
mod turns;

use iced::widget::{Space, button, column, container, mouse_area, row, text};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};
use pm_core::{IdeaPassportView, PoolQuestionItem};

use crate::design::reticle::reticle;
use crate::design::{icons, ui_kit as ui};
use crate::message::Message;
use crate::space::parse_hex_color;
use crate::state::{App, BubbleSection};

/// Wide split-screen inner world of an opened Idea bubble:
/// - Left (~55%): Quiet Focus Dialog + Analogues/Contour + Dilemmas + Turn Tree
/// - Right (~45%): Live 6-Block Passport crystallizing in real time
pub fn bubble_overlay(app: &App) -> Element<'_, Message> {
    let pal = &app.palette;
    let Some(passport) = &app.detail_passport else {
        return Space::new().into();
    };
    let p_shell = pal.clone();

    let header = bubble_header(app, passport);

    let left_scroll = ui::scroll_y(
        pal,
        container(left_workbench(app, passport)).padding(Padding {
            top: 18.0,
            right: 22.0,
            bottom: 28.0,
            left: 24.0,
        }),
    )
    .width(Length::FillPortion(11))
    .height(Length::Fill);

    let right_scroll = ui::scroll_y(
        pal,
        container(passport::live_passport_column(app, passport)).padding(Padding {
            top: 18.0,
            right: 24.0,
            bottom: 28.0,
            left: 22.0,
        }),
    )
    .width(Length::FillPortion(9))
    .height(Length::Fill);

    let right_surface = container(right_scroll)
        .width(Length::FillPortion(9))
        .height(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba(0.032, 0.038, 0.062, 0.65))),
            ..Default::default()
        });

    let split_body = row![left_scroll, ui::v_rule(pal), right_surface]
        .height(Length::Fill)
        .width(Length::Fill);

    let sheet = mouse_area(
        container(
            column![header, ui::h_rule(pal), split_body].height(Length::Fill),
        )
        .max_width(1420)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(move |_| p_shell.modal_style()),
    )
    .on_press(Message::Noop);

    mouse_area(
        container(sheet)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .padding(Padding {
                top: 56.0,
                right: 28.0,
                bottom: 20.0,
                left: 28.0,
            })
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba(0.012, 0.016, 0.034, 0.66))),
                ..Default::default()
            }),
    )
    .on_press(Message::CloseBubble)
    .into()
}

fn bubble_header<'a>(app: &'a App, passport: &'a IdeaPassportView) -> Element<'a, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();
    let ui_semibold = app.ui_config.font_choice.semibold();
    let mono_font = crate::design::fonts::FONT_FIRA_REGULAR;

    let mut aspect_badges = row![].spacing(6).align_y(Alignment::Center);
    for (idx, a) in passport.aspects.iter().enumerate() {
        let col = parse_hex_color(Some(&a.color_hex));
        let is_primary = idx == 0;
        let label = t.aspect_title(&a.key, &a.title);
        let badge_body = row![
            text(if is_primary { "★" } else { "●" }).size(8.5).color(col),
            text(label).size(11.5).font(ui_semibold).color(pal.txt_primary),
        ]
        .spacing(5)
        .align_y(Alignment::Center);

        if is_primary {
            aspect_badges = aspect_badges.push(
                container(badge_body)
                    .padding([3, 9])
                    .style(move |_| container::Style {
                        background: Some(Background::Color(Color { a: 0.16, ..col })),
                        border: Border {
                            color: Color { a: 0.48, ..col },
                            width: 1.0,
                            radius: 8.0.into(),
                        },
                        ..Default::default()
                    }),
            );
        } else {
            let key = a.key.clone();
            aspect_badges = aspect_badges.push(
                button(badge_body)
                    .padding([3, 9])
                    .style(move |_t, status| {
                        let a_bg = match status {
                            button::Status::Hovered => 0.22,
                            _ => 0.11,
                        };
                        button::Style {
                            background: Some(Background::Color(Color { a: a_bg, ..col })),
                            text_color: Color::WHITE,
                            border: Border {
                                color: Color { a: 0.32, ..col },
                                width: 1.0,
                                radius: 8.0.into(),
                            },
                            ..Default::default()
                        }
                    })
                    .on_press(Message::SetPrimaryAspect(key)),
            );
        }
    }

    aspect_badges = aspect_badges.push(ui::ghost_btn(
        pal,
        text(if app.show_aspect_picker {
            t.done_word
        } else if passport.aspects.is_empty() {
            t.add_aspects
        } else {
            "+"
        })
        .size(11.5)
        .font(ui_semibold)
        .color(pal.gold),
        [3, 8],
        Message::ToggleShowAspectPicker,
    ));

    let turn_pill = container(
        text(format!(
            "{} {} · {}",
            t.turn_word, passport.active_turn.turn_number, passport.active_turn.title
        ))
        .size(11.5)
        .font(mono_font)
        .color(pal.txt_secondary),
    )
    .padding([4, 10])
    .style(|_| container::Style {
        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.04))),
        border: Border {
            color: Color::from_rgba(1.0, 1.0, 1.0, 0.08),
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    });

    container(
        row![
            reticle(
                ui::secondary_btn(
                    pal,
                    row![
                        text("←").size(14).font(ui_semibold).color(pal.gold),
                        text(t.back_to_space)
                            .size(12.5)
                            .font(ui_semibold)
                            .color(pal.txt_primary),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                    [6, 12],
                    Message::CloseBubble,
                ),
                pal.gold,
            ),
            Space::new().width(Length::Fixed(8.0)),
            text(&passport.project.title)
                .size(19)
                .font(ui_semibold)
                .color(pal.txt_primary),
            Space::new().width(Length::Fixed(6.0)),
            aspect_badges,
            Space::new().width(Length::Fill),
            turn_pill,
            ui::ghost_btn(
                pal,
                icons::icon(icons::EDIT, 13.5, pal.txt_secondary),
                [6, 8],
                Message::OpenRenameModal,
            ),
            ui::ghost_btn(
                pal,
                row![
                    icons::icon(icons::EXPORT, 12.5, pal.txt_secondary),
                    text(".md")
                        .size(11.5)
                        .font(ui_font)
                        .color(pal.txt_secondary),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
                [5, 8],
                Message::ExportPassportMarkdown,
            ),
            ui::ghost_btn(
                pal,
                text("SPEC+TASKS").size(11).font(mono_font).color(pal.gold),
                [5, 8],
                Message::ExportStarterKit,
            ),
            ui::ghost_btn(
                pal,
                icons::icon(icons::TRASH, 13.5, pal.txt_dim),
                [6, 8],
                Message::RequestDeleteIdea(passport.project.id),
            ),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([12, 18]))
    .into()
}

fn left_workbench<'a>(app: &'a App, passport: &'a IdeaPassportView) -> Element<'a, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();
    let ui_semibold = app.ui_config.font_choice.semibold();
    let mono_font = crate::design::fonts::FONT_FIRA_REGULAR;

    let mut col = column![].spacing(16).width(Length::Fill);

    // Warm context-return strip if the creator left a «На чому я зупинився?» note
    let resume_note = passport.active_turn.resume_note.trim();
    if !resume_note.is_empty() {
        let gold = pal.gold;
        let mut strip_row = row![
            column![
                text(t.resume_banner).size(10).font(mono_font).color(gold),
                text(resume_note)
                    .size(12.5)
                    .font(ui_font)
                    .color(pal.txt_primary),
            ]
            .spacing(2)
            .width(Length::Fill),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        if app.bubble_section != BubbleSection::TurnSteps {
            strip_row = strip_row.push(ui::ghost_btn(
                pal,
                text(t.to_steps).size(11.5).font(ui_semibold).color(gold),
                [4, 9],
                Message::SetBubbleSection(BubbleSection::TurnSteps),
            ));
        }

        col = col.push(
            container(strip_row)
                .width(Length::Fill)
                .padding([9, 12])
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color { a: 0.08, ..gold })),
                    border: Border {
                        color: Color { a: 0.28, ..gold },
                        width: 1.0,
                        radius: 9.0.into(),
                    },
                    ..Default::default()
                }),
        );
    }

    if app.show_aspect_picker || passport.aspects.is_empty() {
        col = col.push(dialog::aspect_picker_panel(app, passport));
    }

    let answered_total = app
        .detail_pool
        .iter()
        .filter(|q| !draft_or_saved(app, q).trim().is_empty())
        .count();
    let c = &passport.clarity;

    let tabs = [
        (
            BubbleSection::Fog,
            t.tab_dialog,
            format!("{answered_total}/{}", app.detail_pool.len()),
        ),
        (
            BubbleSection::Analogues,
            t.tab_analogues,
            format!("{}", passport.analogues.len() + c.capabilities_count),
        ),
        (
            BubbleSection::Dilemmas,
            t.tab_dilemmas,
            if c.open_dilemmas_count > 0 {
                format!("{}!", c.open_dilemmas_count)
            } else {
                format!("{}", c.resolved_dilemmas_count)
            },
        ),
        (
            BubbleSection::TurnSteps,
            t.tab_steps,
            format!("{}/{}", c.active_steps_done, c.active_steps_total),
        ),
    ];

    let mut nav = row![].spacing(6).width(Length::Fill);
    for (sec, label, count) in tabs {
        let active = app.bubble_section == sec;
        nav = nav.push(ui::pill_btn(
            pal,
            row![
                text(label).size(13).font(ui_semibold).color(if active {
                    pal.gold
                } else {
                    pal.txt_secondary
                }),
                text(count).size(11).font(mono_font).color(if active {
                    pal.gold
                } else {
                    pal.txt_dim
                }),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            [7, 12],
            active,
            Message::SetBubbleSection(sec),
        ));
    }
    col = col.push(nav);

    let section_body: Element<'a, Message> = match app.bubble_section {
        BubbleSection::Fog => dialog::focus_dialog_section(app, passport),
        BubbleSection::Analogues => analogues::analogues_and_contour_section(app, passport),
        BubbleSection::Dilemmas => dilemmas::dilemmas_section(app, passport),
        BubbleSection::TurnSteps => turns::turn_steps_section(app, passport),
    };
    col.push(section_body).into()
}

pub(super) fn bricks_panel<'a>(
    app: &'a App,
    heading: &'static str,
    items: Vec<(String, Message)>,
) -> Element<'a, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();
    let ui_semibold = app.ui_config.font_choice.semibold();

    let mut body = column![
        row![
            text(heading).size(11.5).font(ui_semibold).color(pal.gold),
            Space::new().width(Length::Fill),
            ui::ghost_btn(
                pal,
                text(if app.show_bricks {
                    t.hide_arrow
                } else {
                    t.show_arrow
                })
                .size(10.5)
                .font(ui_font)
                .color(pal.txt_dim),
                [2, 6],
                Message::ToggleShowBricks,
            ),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(6);

    if app.show_bricks {
        for (label, msg) in items {
            body = body.push(
                ui::ghost_btn(
                    pal,
                    text(label).size(12).font(ui_font).color(pal.txt_secondary),
                    [5, 9],
                    msg,
                )
                .width(Length::Fill),
            );
        }
    }

    container(body)
        .width(Length::Fill)
        .padding([9, 12])
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba(0.055, 0.065, 0.10, 0.55))),
            border: Border {
                color: Color::from_rgba(1.0, 1.0, 1.0, 0.07),
                width: 1.0,
                radius: 9.0.into(),
            },
            ..Default::default()
        })
        .into()
}

pub(super) fn draft_or_saved<'a>(app: &'a App, q: &'a PoolQuestionItem) -> &'a str {
    app.answer_drafts
        .get(&q.question_key)
        .map(String::as_str)
        .unwrap_or(q.answer_text.as_str())
}

pub(super) fn single_line_preview(raw: &str, max_chars: usize) -> String {
    let flat: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let chars: Vec<char> = flat.chars().collect();
    if chars.len() <= max_chars {
        flat
    } else {
        let mut s: String = chars[..max_chars - 1].iter().collect();
        s.push('…');
        s
    }
}
