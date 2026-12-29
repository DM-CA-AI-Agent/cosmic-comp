// SPDX-License-Identifier: GPL-3.0-only

//! The toolbar shown while the screen is magnified.

use gpui::{AnyElement, App, SharedString, div, prelude::*, px};

use crate::{
    Handlers, Ui, View,
    style::{icon, rgba},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomBarMessage {
    Decrease,
    Increase,
    Increment,
    More,
    Close,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ZoomBar {
    pub level: SharedString,
    pub increment: SharedString,
}

impl View for ZoomBar {
    type Message = ZoomBarMessage;

    fn render(&self, ui: &mut Ui<ZoomBarMessage>, cx: &App) -> AnyElement {
        let theme = ui.theme();
        let component = &theme.background(theme.frosted_system_interface).component;
        let on = rgba(component.on);
        let divider = || div().w(px(1.0)).h_full().bg(rgba(component.divider));
        let mut button = |id: u32, message, content: AnyElement| {
            let background = if ui.is_pressed(id) {
                Some(rgba(component.pressed))
            } else if ui.is_hovered(id) {
                Some(rgba(component.hover))
            } else {
                None
            };
            let element = div()
                .h(px(32.0))
                .min_w(px(32.0))
                .px(px(8.0))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(4.0))
                .rounded_full()
                .when_some(background, |element, color| element.bg(color))
                .child(content);
            ui.region(
                id,
                Handlers {
                    click: Some(message),
                    ..Default::default()
                },
                element,
            )
        };
        let symbol = |name| icon(name, px(16.0), on, cx);

        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .p(px(8.0))
            .border_1()
            .border_color(rgba(component.divider))
            .rounded(px(theme.radius_s()[0]))
            .bg(rgba(component.base))
            .text_color(on)
            .child(button(
                0,
                ZoomBarMessage::Decrease,
                symbol("list-remove-symbolic"),
            ))
            .child(self.level.clone())
            .child(button(
                1,
                ZoomBarMessage::Increase,
                symbol("list-add-symbolic"),
            ))
            .child(div().h(px(32.0)).child(divider()))
            .child(button(
                2,
                ZoomBarMessage::Increment,
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(self.increment.clone())
                    .child(symbol("pan-down-symbolic"))
                    .into_any_element(),
            ))
            .child(button(
                3,
                ZoomBarMessage::More,
                symbol("view-more-symbolic"),
            ))
            .child(div().h(px(32.0)).child(divider()))
            .child(button(
                4,
                ZoomBarMessage::Close,
                symbol("window-close-symbolic"),
            ))
            .into_any_element()
    }
}
