pub mod bubble;
pub mod modals;

use iced::widget::{Space, button, canvas, column, container, row, stack, text};
use iced::{Alignment, Color, Element, Length, Padding};

use crate::design::{icons, ui_kit as ui};
use crate::design::window_frame::{floating_top_chrome, resize_overlay};
use crate::message::Message;
use crate::space::{IdeaSpaceCanvas, parse_hex_color};
use crate::state::App;

impl App {
    pub fn view(&self) -> Element<'_, Message> {
        let pal = &self.palette;
        let t = self.tr();
        let ui_font = self.ui_config.font_choice.regular();
        let ui_semibold = self.ui_config.font_choice.semibold();
        let mono_font = crate::design::fonts::FONT_FIRA_REGULAR;

        // Layer 0: Full-bleed 60 FPS GPU Idea Space with living dendrites & pan/zoom
        let space_canvas = canvas(IdeaSpaceCanvas {
            physics: &self.physics,
            pal,
            tr: t,
            bg_cache: &self.bg_cache,
            grid_cache: &self.grid_cache,
            ui_font,
            ui_semibold,
            mono_font,
            interactive: self.open_bubble_id.is_none()
                && self.active_modal.is_none()
                && !self.menu_open,
        })
        .width(Length::Fill)
        .height(Length::Fill);

        // Layer 1: Minimal floating top chrome
        let top_chrome = floating_top_chrome(
            pal,
            t,
            &self.active_profile_name,
            self.physics.bubbles.len(),
            ui_font,
            ui_semibold,
            mono_font,
            self.menu_open,
            self.search_open,
            &self.search_query,
            self.search_input_id.clone(),
            Message::ToggleMenu,
            Message::OpenProfilesModal,
            Message::ToggleSearch,
            Message::SearchQueryChanged,
            Message::ClearSearch,
            Message::TitlebarPressed,
            Message::MinimizeWindow,
            Message::ToggleMaximize,
            Message::CloseWindow,
        );

        let mut layers: Vec<Element<'_, Message>> = vec![
            space_canvas.into(),
            container(top_chrome)
                .width(Length::Fill)
                .align_y(Alignment::Start)
                .into(),
        ];

        // Layer 2: Either Space overlays (aspect filter + spark capsule) OR focused Bubble World
        if self.open_bubble_id.is_some() {
            layers.push(bubble::bubble_overlay(self));
        } else {
            layers.push(space_aspect_filter_bar(self));
            layers.push(floating_spark_capsule(self));
        }

        // Layer 3: Compact dropdown menu
        if self.menu_open {
            layers.push(modals::app_menu_overlay(self));
        }

        // Layer 4: Active modal
        if let Some(modal) = &self.active_modal {
            layers.push(modals::modal_overlay(self, modal));
        }

        // Layer 5: Floating toast banner
        if let Some((msg, kind, _)) = &self.toast {
            layers.push(modals::toast_banner(pal, msg, *kind, ui_font));
        }

        // Layer 6: Frameless 8-direction resize zones
        layers.push(resize_overlay(Message::DragResize));

        stack(layers)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

/// Subtle floating top-center aspect filter strip + Fit All & camera reset pills.
fn space_aspect_filter_bar(app: &App) -> Element<'_, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();
    let mono_font = crate::design::fonts::FONT_FIRA_REGULAR;

    let all_active = app.aspect_filter.is_none();
    let mut pills = row![ui::pill_btn(
        pal,
        text(t.filter_all).size(11).font(ui_font).color(if all_active {
            pal.gold
        } else {
            pal.txt_secondary
        }),
        [3, 9],
        all_active,
        Message::SetAspectFilter(None),
    )]
    .spacing(4)
    .align_y(Alignment::Center);

    for aspect in &app.all_aspects {
        let is_active = app.aspect_filter.as_deref() == Some(aspect.key.as_str());
        let dot_col = parse_hex_color(Some(&aspect.color_hex));
        let label = t.aspect_title(&aspect.key, &aspect.title);
        pills = pills.push(ui::pill_btn(
            pal,
            row![
                text("●").size(8).color(dot_col),
                text(label).size(11).font(ui_font).color(if is_active {
                    pal.txt_primary
                } else {
                    pal.txt_secondary
                }),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
            [3, 8],
            is_active,
            Message::SetAspectFilter(Some(aspect.key.clone())),
        ));
    }

    if !app.physics.bubbles.is_empty() {
        pills = pills.push(ui::ghost_btn(
            pal,
            text(t.fit_all)
                .size(10.5)
                .font(ui_font)
                .color(pal.txt_secondary),
            [3, 8],
            Message::FitAllBubbles,
        ));
    }

    if app.physics.is_camera_transformed() {
        let pct = (app.physics.camera_zoom * 100.0).round() as i32;
        pills = pills.push(ui::secondary_btn(
            pal,
            text(format!("{pct}% · {}", t.reset_camera))
                .size(10)
                .font(mono_font)
                .color(pal.gold),
            [3, 8],
            Message::ResetCamera,
        ));
    }

    let p_bar = pal.clone();
    let bar = container(pills)
        .padding([4, 8])
        .style(move |_| p_bar.panel_style());

    column![
        Space::new().height(Length::Fixed(58.0)),
        container(bar)
            .width(Length::Fill)
            .align_x(Alignment::Center),
    ]
    .width(Length::Fill)
    .into()
}

/// Floating bottom-center capsule for effortless 1-second idea capture directly into Space.
fn floating_spark_capsule(app: &App) -> Element<'_, Message> {
    let pal = &app.palette;
    let t = app.tr();
    let ui_font = app.ui_config.font_choice.regular();
    let ui_semibold = app.ui_config.font_choice.semibold();

    let p_cap = pal.clone();
    let p_btn = pal.clone();
    let can_submit = !app.spark_input.trim().is_empty();
    let fg_col = if can_submit {
        Color::from_rgb(0.06, 0.07, 0.10)
    } else {
        pal.txt_dim
    };

    let send_btn = button(
        row![
            icons::icon(icons::PLUS, 14.0, fg_col),
            text(t.spark_btn).size(12).font(ui_semibold).color(fg_col),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding([7, 14])
    .style(move |_t, s| {
        if can_submit {
            p_btn.primary_btn_style(s)
        } else {
            p_btn.secondary_btn_style(s)
        }
    })
    .on_press(Message::SubmitSpark);

    let capsule = container(
        row![
            icons::icon(icons::SPARK, 16.0, pal.gold),
            ui::input(
                pal,
                t.spark_placeholder,
                &app.spark_input,
                ui_font,
                13.0,
                [8, 10],
                Message::SparkInputChanged,
            )
            .id(app.spark_input_id.clone())
            .on_submit(Message::SubmitSpark)
            .width(Length::Fill),
            send_btn,
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .max_width(640)
    .padding([8, 12])
    .style(move |_| p_cap.modal_style());

    column![
        Space::new().height(Length::Fill),
        container(capsule)
            .width(Length::Fill)
            .align_x(Alignment::Center)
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
