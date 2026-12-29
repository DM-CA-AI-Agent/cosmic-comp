// SPDX-License-Identifier: GPL-3.0-only

//! The title bar the compositor draws on windows that don't draw their own.

use gpui::{AnyElement, App, FontWeight, SharedString, div, prelude::*, px};

use crate::{
    Handlers, Ui, View,
    style::{alpha, icon, rgba},
};

pub const HEADER_HEIGHT: f32 = 36.0;

const BAR: u32 = 0;
const MINIMIZE: u32 = 1;
const MAXIMIZE: u32 = 2;
const CLOSE: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderMessage {
    Drag,
    Menu,
    Minimize,
    Maximize,
    Close,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Header {
    pub title: SharedString,
    pub focused: bool,
    pub maximized: bool,
    pub sharp_corners: bool,
    pub minimize_button: bool,
    pub maximize_button: bool,
}

impl View for Header {
    type Message = HeaderMessage;

    fn render(&self, ui: &mut Ui<HeaderMessage>, cx: &App) -> AnyElement {
        let theme = ui.theme();
        let surface = theme.background(false);
        let (icons, text) = if self.focused {
            (rgba(theme.accent_text_color()), rgba(surface.on))
        } else {
            let mut unfocused = rgba(surface.component.on);
            unfocused = alpha(unfocused, 0.5);
            (unfocused, unfocused)
        };

        let mut buttons = div().flex().gap(px(theme.space_xxs().into()));
        let controls = [
            (
                self.minimize_button,
                MINIMIZE,
                "window-minimize-symbolic",
                HeaderMessage::Minimize,
            ),
            (
                self.maximize_button,
                MAXIMIZE,
                if self.maximized {
                    "window-restore-symbolic"
                } else {
                    "window-maximize-symbolic"
                },
                HeaderMessage::Maximize,
            ),
            (true, CLOSE, "window-close-symbolic", HeaderMessage::Close),
        ];
        for (shown, id, name, message) in controls {
            if !shown {
                continue;
            }
            let background = if ui.is_pressed(id) {
                rgba(theme.icon_button.pressed)
            } else if ui.is_hovered(id) {
                rgba(theme.icon_button.hover)
            } else {
                rgba(theme.icon_button.base)
            };
            let button = div()
                .size(px(32.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(background)
                .child(icon(name, px(16.0), icons, cx));
            buttons = buttons.child(ui.region(
                id,
                Handlers {
                    click: Some(message),
                    ..Default::default()
                },
                button,
            ));
        }

        // As wide as the buttons on the left too, so the title stays centred.
        let count = 1 + u32::from(self.minimize_button) + u32::from(self.maximize_button);
        let side = px(count as f32 * 32.0 + (count - 1) as f32 * f32::from(theme.space_xxs()));

        let radius = if self.sharp_corners {
            theme.radius_0()[0]
        } else {
            let radius = theme.radius_s()[0];
            if radius < 4.0 { radius } else { radius + 4.0 }
        };

        let bar = div()
            .w_full()
            .h(px(HEADER_HEIGHT))
            .px(px(8.0))
            .py(px(2.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .rounded_t(px(radius))
            .bg(rgba(surface.base))
            .child(
                ui.region(
                    BAR,
                    Handlers {
                        press: Some(HeaderMessage::Drag),
                        double_click: Some(HeaderMessage::Maximize),
                        right_press: Some(HeaderMessage::Menu),
                        ..Default::default()
                    },
                    div().absolute().top_0().left_0().size_full(),
                )
                // Under the buttons, which are added after it.
                .absolute(),
            )
            .child(div().w(side).flex_shrink_0())
            .child(
                div().flex_1().min_w_0().flex().justify_center().child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .text_color(text)
                        .truncate()
                        .child(self.title.clone()),
                ),
            )
            .child(div().w(side).flex().justify_end().child(buttons));
        bar.into_any_element()
    }
}
