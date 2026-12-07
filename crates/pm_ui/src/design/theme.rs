use iced::border::{self, Radius};
use iced::gradient::{self, Gradient};
use iced::theme::Palette;
use iced::widget::{
    button, checkbox, container, progress_bar, rule, scrollable, text_editor, text_input,
};
use iced::{Background, Border, Color, Degrees, Shadow, Theme, Vector};

const fn rgb(hex: u32) -> Color {
    Color::from_rgb(
        ((hex >> 16) & 0xFF) as f32 / 255.0,
        ((hex >> 8) & 0xFF) as f32 / 255.0,
        (hex & 0xFF) as f32 / 255.0,
    )
}

const fn rgba(hex: u32, a: f32) -> Color {
    Color::from_rgba(
        ((hex >> 16) & 0xFF) as f32 / 255.0,
        ((hex >> 8) & 0xFF) as f32 / 255.0,
        (hex & 0xFF) as f32 / 255.0,
        a,
    )
}

fn lin_grad(angle_deg: f32, stops: &[(f32, Color)]) -> Gradient {
    let mut g = gradient::Linear::new(Degrees(angle_deg));
    for &(offset, color) in stops {
        g = g.add_stop(offset, color);
    }
    Gradient::Linear(g)
}

/// Bespoke "Кодекс Архітектора" (Obsidian + Burnished Gold + Emerald) design palette.
#[derive(Clone, Debug)]
pub struct CodexPalette {
    pub bg_surface: Gradient,
    pub bg_modal: Gradient,
    pub bg_card: Gradient,
    pub bg_card_selected: Gradient,
    pub bg_input: Color,
    pub btn_base: Gradient,
    pub btn_hover: Gradient,
    pub btn_active: Gradient,
    pub gold_gradient: Gradient,
    pub emerald_gradient: Gradient,
    pub gold: Color,
    pub gold_soft: Color,
    pub emerald: Color,
    pub amber: Color,
    pub crimson: Color,
    pub border_subtle: Color,
    pub border_main: Color,
    pub border_gold: Color,
    pub border_bevel: Color,
    pub shadow_color: Color,
    pub txt_primary: Color,
    pub txt_secondary: Color,
    pub txt_dim: Color,
    pub txt_inverse: Color,
    pub option_bg: Color,
}

impl Default for CodexPalette {
    fn default() -> Self {
        Self::obsidian()
    }
}

impl CodexPalette {
    pub fn obsidian() -> Self {
        Self {
            bg_surface: lin_grad(165.0, &[(0.0, rgb(0x13161E)), (1.0, rgb(0x0E1016))]),
            bg_modal: lin_grad(155.0, &[(0.0, rgb(0x181B25)), (1.0, rgb(0x10121A))]),
            bg_card: lin_grad(145.0, &[(0.0, rgb(0x171A24)), (1.0, rgb(0x12151D))]),
            bg_card_selected: lin_grad(
                135.0,
                &[
                    (0.0, rgb(0x262118)),
                    (0.55, rgb(0x1B1A1C)),
                    (1.0, rgb(0x181C26)),
                ],
            ),
            bg_input: rgb(0x0B0D13),
            btn_base: lin_grad(145.0, &[(0.0, rgb(0x1E222E)), (1.0, rgb(0x151822))]),
            btn_hover: lin_grad(135.0, &[(0.0, rgb(0x2E2A20)), (1.0, rgb(0x1E2330))]),
            btn_active: lin_grad(145.0, &[(0.0, rgb(0x0E1016)), (1.0, rgb(0x181C26))]),
            gold_gradient: lin_grad(
                135.0,
                &[
                    (0.0, rgb(0xF2CA6B)),
                    (0.55, rgb(0xD9A243)),
                    (1.0, rgb(0xB87E2A)),
                ],
            ),
            emerald_gradient: lin_grad(
                135.0,
                &[
                    (0.0, rgb(0x52DDA0)),
                    (0.55, rgb(0x2FB57D)),
                    (1.0, rgb(0x208C62)),
                ],
            ),
            gold: rgb(0xE6B655),
            gold_soft: rgba(0xE6B655, 0.14),
            emerald: rgb(0x3CD191),
            amber: rgb(0xE09B4B),
            crimson: rgb(0xDE5B66),
            border_subtle: rgba(0x9BA6BE, 0.14),
            border_main: rgba(0x9BA6BE, 0.25),
            border_gold: rgba(0xE6B655, 0.58),
            border_bevel: rgba(0xF2D492, 0.45),
            shadow_color: rgba(0x020306, 0.55),
            txt_primary: rgb(0xF0EEE9),
            txt_secondary: rgb(0x9CA3B4),
            txt_dim: rgb(0x636A7B),
            txt_inverse: rgb(0x0D0E12),
            option_bg: rgb(0x131620),
        }
    }

    pub fn to_iced_theme(&self) -> Theme {
        Theme::custom(
            "Architect Codex",
            Palette {
                background: self.bg_input,
                text: self.txt_primary,
                primary: self.gold,
                success: self.emerald,
                warning: self.amber,
                danger: self.crimson,
            },
        )
    }

    pub fn panel_style(&self) -> container::Style {
        container::Style {
            text_color: Some(self.txt_primary),
            background: Some(Background::Gradient(self.bg_surface)),
            border: Border {
                color: self.border_main,
                width: 1.0,
                radius: Radius::new(12.0),
            },
            shadow: Shadow {
                color: self.shadow_color,
                offset: Vector::new(0.0, 5.0),
                blur_radius: 16.0,
            },
            snap: true,
        }
    }

    pub fn modal_style(&self) -> container::Style {
        container::Style {
            text_color: Some(self.txt_primary),
            background: Some(Background::Gradient(self.bg_modal)),
            border: Border {
                color: self.border_gold,
                width: 1.0,
                radius: Radius::new(12.0),
            },
            shadow: Shadow {
                color: self.shadow_color,
                offset: Vector::new(0.0, 12.0),
                blur_radius: 28.0,
            },
            snap: true,
        }
    }

    pub fn card_style(&self, selected: bool) -> container::Style {
        container::Style {
            text_color: Some(self.txt_primary),
            background: Some(Background::Gradient(if selected {
                self.bg_card_selected
            } else {
                self.bg_card
            })),
            border: Border {
                color: if selected {
                    self.gold
                } else {
                    self.border_subtle
                },
                width: if selected { 1.3 } else { 1.0 },
                radius: Radius::new(9.0),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }

    pub fn primary_btn_style(&self, status: button::Status) -> button::Style {
        let bg = match status {
            button::Status::Pressed => Background::Gradient(self.btn_active),
            _ => Background::Gradient(self.gold_gradient),
        };
        let border_color = match status {
            button::Status::Hovered => self.border_bevel,
            _ => Color::TRANSPARENT,
        };
        button::Style {
            background: Some(bg),
            text_color: self.txt_inverse,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: Radius::new(8.0),
            },
            shadow: Shadow {
                color: self.shadow_color,
                offset: Vector::new(0.0, 3.0),
                blur_radius: 8.0,
            },
            snap: true,
        }
    }

    pub fn secondary_btn_style(&self, status: button::Status) -> button::Style {
        let (bg, border_c) = match status {
            button::Status::Hovered => (Background::Gradient(self.btn_hover), self.border_gold),
            button::Status::Pressed => (Background::Gradient(self.btn_active), self.gold),
            button::Status::Disabled => (
                Background::Color(rgba(0x0B0D13, 0.45)),
                self.border_subtle,
            ),
            button::Status::Active => (Background::Gradient(self.btn_base), self.border_main),
        };
        button::Style {
            background: Some(bg),
            text_color: if status == button::Status::Disabled {
                self.txt_dim
            } else {
                self.txt_primary
            },
            border: Border {
                color: border_c,
                width: 1.0,
                radius: Radius::new(8.0),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }

    pub fn active_pill_btn_style(&self, status: button::Status) -> button::Style {
        let bg = match status {
            button::Status::Hovered => Background::Gradient(self.btn_hover),
            _ => Background::Color(self.gold_soft),
        };
        button::Style {
            background: Some(bg),
            text_color: self.gold,
            border: Border {
                color: self.gold,
                width: 1.0,
                radius: Radius::new(8.0),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }

    pub fn ghost_btn_style(&self, status: button::Status) -> button::Style {
        let (bg, border_c) = match status {
            button::Status::Hovered => (Background::Gradient(self.btn_base), self.border_main),
            button::Status::Pressed => (Background::Gradient(self.btn_active), self.gold),
            _ => (Background::Color(Color::TRANSPARENT), Color::TRANSPARENT),
        };
        button::Style {
            background: Some(bg),
            text_color: self.txt_primary,
            border: Border {
                color: border_c,
                width: 1.0,
                radius: Radius::new(8.0),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }

    pub fn danger_btn_style(&self, status: button::Status) -> button::Style {
        let bg = match status {
            button::Status::Hovered => Color {
                a: 0.9,
                ..self.crimson
            },
            _ => self.crimson,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: self.txt_inverse,
            border: Border {
                color: Color::TRANSPARENT,
                width: 1.0,
                radius: Radius::new(8.0),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }

    pub fn input_style(&self, status: text_input::Status) -> text_input::Style {
        let border_color = match status {
            text_input::Status::Focused { .. } => self.gold,
            text_input::Status::Hovered => self.border_main,
            _ => self.border_subtle,
        };
        text_input::Style {
            background: Background::Color(self.bg_input),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: Radius::new(8.0),
            },
            icon: self.txt_secondary,
            placeholder: Color {
                a: 0.6,
                ..self.txt_secondary
            },
            value: self.txt_primary,
            selection: self.gold_soft,
        }
    }

    pub fn editor_style(&self, status: text_editor::Status) -> text_editor::Style {
        let border_color = match status {
            text_editor::Status::Focused { .. } => self.gold,
            text_editor::Status::Hovered => self.border_main,
            _ => self.border_subtle,
        };
        text_editor::Style {
            background: Background::Color(self.bg_input),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: Radius::new(9.0),
            },
            placeholder: Color {
                a: 0.55,
                ..self.txt_secondary
            },
            value: self.txt_primary,
            selection: self.gold_soft,
        }
    }

    pub fn checkbox_style(&self, status: checkbox::Status) -> checkbox::Style {
        let (is_checked, hovered) = match status {
            checkbox::Status::Active { is_checked } => (is_checked, false),
            checkbox::Status::Hovered { is_checked } => (is_checked, true),
            checkbox::Status::Disabled { is_checked } => (is_checked, false),
        };
        checkbox::Style {
            background: if is_checked {
                Background::Gradient(self.emerald_gradient)
            } else {
                Background::Color(self.bg_input)
            },
            icon_color: self.txt_inverse,
            border: Border {
                color: if is_checked {
                    self.emerald
                } else if hovered {
                    self.gold
                } else {
                    self.border_main
                },
                width: 1.2,
                radius: Radius::new(5.0),
            },
            text_color: Some(self.txt_primary),
        }
    }

    pub fn sleek_scrollbar() -> scrollable::Direction {
        scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(5)
                .margin(6)
                .scroller_width(5),
        )
    }

    pub fn scrollable_style(&self, status: scrollable::Status) -> scrollable::Style {
        let hovered = matches!(
            status,
            scrollable::Status::Hovered {
                is_vertical_scrollbar_hovered: true,
                ..
            } | scrollable::Status::Dragged {
                is_vertical_scrollbar_dragged: true,
                ..
            }
        );
        let rail = scrollable::Rail {
            background: None,
            border: border::rounded(4),
            scroller: scrollable::Scroller {
                background: Background::Color(if hovered {
                    rgba(0xD8B168, 0.72)
                } else {
                    rgba(0x9A9EB5, 0.24)
                }),
                border: border::rounded(4),
            },
        };
        scrollable::Style {
            container: container::Style::default(),
            vertical_rail: rail,
            horizontal_rail: rail,
            gap: None,
            auto_scroll: scrollable::AutoScroll {
                background: Background::Color(self.option_bg),
                border: Border {
                    color: self.border_main,
                    width: 1.0,
                    radius: Radius::new(99.0),
                },
                shadow: Shadow::default(),
                icon: self.txt_primary,
            },
        }
    }

    pub fn rule_style(&self) -> rule::Style {
        rule::Style {
            color: self.border_subtle,
            radius: Radius::new(1.0),
            fill_mode: rule::FillMode::Full,
            snap: true,
        }
    }

    pub fn progress_bar_style(&self) -> progress_bar::Style {
        progress_bar::Style {
            background: Background::Color(self.bg_input),
            bar: Background::Gradient(self.emerald_gradient),
            border: Border {
                color: self.border_subtle,
                width: 1.0,
                radius: Radius::new(6.0),
            },
        }
    }
}
