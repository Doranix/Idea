use iced::mouse;
use iced::widget::{Space, button, column, container, mouse_area, row, text, text_input};
use iced::window::Direction;
use iced::{Alignment, Element, Font, Length, Padding};

use crate::design::icons;
use crate::design::reticle::reticle;
use crate::design::theme::CodexPalette;
use crate::i18n::Tr;

/// Minimal floating top overlay over the full-bleed Idea Space:
/// - Top-left: translucent menu + `<app_badge> · <profile>` pill
/// - Center: invisible draggable window area
/// - Top-right: compact search toggle/pill + frameless window controls
#[allow(clippy::too_many_arguments)]
pub fn floating_top_chrome<'a, Message: Clone + 'a>(
    pal: &CodexPalette,
    t: &'static Tr,
    profile_name: &'a str,
    idea_count: usize,
    ui_font: Font,
    ui_semibold: Font,
    mono_font: Font,
    menu_active: bool,
    search_open: bool,
    search_query: &'a str,
    search_id: iced::widget::Id,
    on_toggle_menu: Message,
    on_open_profiles: Message,
    on_toggle_search: Message,
    on_search_changed: fn(String) -> Message,
    on_clear_search: Message,
    on_drag: Message,
    on_minimize: Message,
    on_toggle_maximize: Message,
    on_close: Message,
) -> Element<'a, Message> {
    let p_menu = pal.clone();
    let p_prof = pal.clone();
    let p_pill_l = pal.clone();
    let p_pill_r = pal.clone();
    let p_min = pal.clone();
    let p_max = pal.clone();
    let p_close = pal.clone();
    let p_sbtn = pal.clone();
    let p_sinp = pal.clone();
    let p_sclr = pal.clone();

    let left_pill = container(
        row![
            reticle(
                button(icons::icon(icons::MENU, 15.0, pal.txt_primary))
                    .padding([5, 8])
                    .style(move |_t, s| {
                        if menu_active {
                            p_menu.active_pill_btn_style(s)
                        } else {
                            p_menu.ghost_btn_style(s)
                        }
                    })
                    .on_press(on_toggle_menu),
                pal.gold,
            ),
            icons::icon(icons::SPARK, 14.0, pal.gold),
            text(t.app_badge)
                .size(13)
                .font(ui_semibold)
                .color(pal.txt_primary),
            text(format!("· {idea_count}"))
                .size(11)
                .font(mono_font)
                .color(pal.txt_secondary),
            button(
                text(profile_name)
                    .size(11)
                    .font(mono_font)
                    .color(pal.gold),
            )
            .padding([3, 8])
            .style(move |_t, s| p_prof.ghost_btn_style(s))
            .on_press(on_open_profiles),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([4, 8])
    .style(move |_| p_pill_l.panel_style());

    let drag_zone = mouse_area(Space::new().width(Length::Fill).height(Length::Fixed(38.0)))
        .on_press(on_drag);

    let mut right_row = row![].spacing(4).align_y(Alignment::Center);

    if search_open || !search_query.is_empty() {
        right_row = right_row.push(
            text_input(t.search_placeholder, search_query)
                .id(search_id)
                .on_input(on_search_changed)
                .font(ui_font)
                .size(12)
                .padding([5, 9])
                .width(Length::Fixed(180.0))
                .style(move |_t, s| p_sinp.input_style(s)),
        );
        if !search_query.is_empty() {
            right_row = right_row.push(
                button(icons::icon(icons::CLOSE, 11.0, pal.txt_secondary))
                    .padding([5, 6])
                    .style(move |_t, s| p_sclr.ghost_btn_style(s))
                    .on_press(on_clear_search),
            );
        }
    }

    right_row = right_row
        .push(
            button(icons::icon(
                icons::SEARCH,
                14.0,
                if search_open || !search_query.is_empty() {
                    pal.gold
                } else {
                    pal.txt_secondary
                },
            ))
            .width(30)
            .height(28)
            .style(move |_t, s| p_sbtn.ghost_btn_style(s))
            .on_press(on_toggle_search),
        )
        .push(
            button(icons::icon(icons::MINIMIZE, 12.0, pal.txt_secondary))
                .width(30)
                .height(28)
                .style(move |_t, s| p_min.ghost_btn_style(s))
                .on_press(on_minimize),
        )
        .push(
            button(icons::icon(icons::MAXIMIZE, 11.0, pal.txt_secondary))
                .width(30)
                .height(28)
                .style(move |_t, s| p_max.ghost_btn_style(s))
                .on_press(on_toggle_maximize),
        )
        .push(
            button(icons::icon(icons::CLOSE, 12.0, pal.txt_secondary))
                .width(30)
                .height(28)
                .style(move |_t, s| match s {
                    button::Status::Hovered | button::Status::Pressed => p_close.danger_btn_style(s),
                    _ => p_close.ghost_btn_style(s),
                })
                .on_press(on_close),
        );

    let right_pill = container(right_row)
        .padding([4, 6])
        .style(move |_| p_pill_r.panel_style());

    container(
        row![left_pill, drag_zone, right_pill]
            .align_y(Alignment::Center)
            .spacing(10),
    )
    .width(Length::Fill)
    .padding(Padding::from([12, 14]))
    .into()
}

/// Transparent 5px perimeter overlay enabling native OS edge/corner resizing for frameless windows.
pub fn resize_overlay<'a, Message: Clone + 'a>(
    on_resize: impl Fn(Direction) -> Message,
) -> Element<'a, Message> {
    let edge = 5.0;
    let corner = 10.0;

    let zone = |w: Length, h: Length, dir: Direction, cursor: mouse::Interaction| {
        mouse_area(Space::new().width(w).height(h))
            .interaction(cursor)
            .on_press(on_resize(dir))
    };

    let top_row = row![
        zone(
            Length::Fixed(corner),
            Length::Fixed(edge),
            Direction::NorthWest,
            mouse::Interaction::ResizingDiagonallyDown,
        ),
        zone(
            Length::Fill,
            Length::Fixed(edge),
            Direction::North,
            mouse::Interaction::ResizingVertically,
        ),
        zone(
            Length::Fixed(corner),
            Length::Fixed(edge),
            Direction::NorthEast,
            mouse::Interaction::ResizingDiagonallyUp,
        ),
    ];

    let mid_row = row![
        zone(
            Length::Fixed(edge),
            Length::Fill,
            Direction::West,
            mouse::Interaction::ResizingHorizontally,
        ),
        Space::new().width(Length::Fill).height(Length::Fill),
        zone(
            Length::Fixed(edge),
            Length::Fill,
            Direction::East,
            mouse::Interaction::ResizingHorizontally,
        ),
    ]
    .height(Length::Fill);

    let bottom_row = row![
        zone(
            Length::Fixed(corner),
            Length::Fixed(edge),
            Direction::SouthWest,
            mouse::Interaction::ResizingDiagonallyUp,
        ),
        zone(
            Length::Fill,
            Length::Fixed(edge),
            Direction::South,
            mouse::Interaction::ResizingVertically,
        ),
        zone(
            Length::Fixed(corner),
            Length::Fixed(edge),
            Direction::SouthEast,
            mouse::Interaction::ResizingDiagonallyDown,
        ),
    ];

    column![top_row, mid_row, bottom_row]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
