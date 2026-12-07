#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod design;
mod i18n;
mod layout_store;
mod message;
mod space;
mod state;
mod update;
mod view;

use iced::{Size, window};

use crate::config::UiConfig;
use crate::design::fonts;
use crate::state::App;

const APP_ICON_RGBA: &[u8] = include_bytes!("../assets/icon_64.rgba");

fn load_window_icon() -> Option<window::Icon> {
    window::icon::from_rgba(APP_ICON_RGBA.to_vec(), 64, 64).ok()
}

pub fn main() -> iced::Result {
    let initial_cfg = UiConfig::load();

    #[cfg(target_os = "linux")]
    let platform_specific = window::settings::PlatformSpecific {
        application_id: String::from("idea-space"),
        ..Default::default()
    };
    #[cfg(not(target_os = "linux"))]
    let platform_specific = window::settings::PlatformSpecific::default();

    let mut builder = iced::application(App::boot, App::update, App::view)
        .title(App::title)
        .theme(App::theme)
        .subscription(App::subscription)
        .default_font(initial_cfg.font_choice.regular())
        .window(window::Settings {
            size: Size::new(1280.0, 820.0),
            min_size: Some(Size::new(920.0, 620.0)),
            position: window::Position::Centered,
            resizable: true,
            decorations: false,
            transparent: false,
            icon: load_window_icon(),
            platform_specific,
            ..window::Settings::default()
        });

    for bytes in fonts::all_font_bytes() {
        builder = builder.font(bytes);
    }

    builder.run()
}
