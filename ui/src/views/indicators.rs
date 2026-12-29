// SPDX-License-Identifier: GPL-3.0-only

//! The hints shown while windows are moved and resized.

use cosmic_theme::Theme;
use gpui::{AnyElement, App, Div, FontWeight, SharedString, div, prelude::*, px};

use crate::{
    Ui, View,
    style::{frosted, icon, rgba},
};

/// The accent coloured card the hints sit on.
fn card(theme: &Theme) -> Div {
    div()
        .flex()
        .items_center()
        .rounded(px(theme.radius_s()[0]))
        .bg(frosted(
            theme.accent_color(),
            theme,
            theme.frosted_system_interface,
        ))
        .text_color(rgba(theme.accent.on))
}

/// An icon and what letting go will do, over the target window.
#[derive(Clone, Debug, PartialEq)]
pub struct Badge {
    pub icon: &'static str,
    pub label: SharedString,
}

impl View for Badge {
    type Message = ();

    fn render(&self, ui: &mut Ui<()>, cx: &App) -> AnyElement {
        let theme = ui.theme();
        card(&theme)
            .p(px(32.0))
            .gap(px(16.0))
            .child(icon(self.icon, px(32.0), rgba(theme.accent.on), cx))
            .child(
                div()
                    .text_size(px(24.0))
                    .line_height(px(32.0))
                    .child(self.label.clone()),
            )
            .into_any_element()
    }
}

/// The shortcuts that grow and shrink a window while resizing with the keyboard.
#[derive(Clone, Debug, PartialEq)]
pub struct ResizeHint {
    pub grow_shortcut: SharedString,
    pub grow: SharedString,
    pub shrink_shortcut: SharedString,
    pub shrink: SharedString,
}

impl View for ResizeHint {
    type Message = ();

    fn render(&self, ui: &mut Ui<()>, _cx: &App) -> AnyElement {
        let theme = ui.theme();
        let key = |text: &SharedString| div().font_weight(FontWeight::BOLD).child(text.clone());
        card(&theme)
            .p(px(32.0))
            .child(key(&self.grow_shortcut))
            .child(self.grow.clone())
            .child(div().w(px(40.0)))
            .child(key(&self.shrink_shortcut))
            .child(self.shrink.clone())
            .into_any_element()
    }
}

/// One edge's arrow while resizing with the keyboard.
#[derive(Clone, Debug, PartialEq)]
pub struct Arrow {
    pub icon: &'static str,
}

impl View for Arrow {
    type Message = ();

    fn render(&self, ui: &mut Ui<()>, cx: &App) -> AnyElement {
        let theme = ui.theme();
        card(&theme)
            .p(px(8.0))
            .child(icon(self.icon, px(20.0), rgba(theme.accent.on), cx))
            .into_any_element()
    }
}
