// SPDX-License-Identifier: GPL-3.0-only

//! The menus the compositor opens on headers, tabs and the zoom toolbar.

use gpui::{AnyElement, App, SharedString, div, prelude::*, px};

use crate::{
    Handlers, Ui, View,
    style::{alpha, icon, rgba},
};

#[derive(Clone, Debug, PartialEq)]
pub enum MenuEntry {
    Separator,
    Entry {
        title: SharedString,
        shortcut: Option<SharedString>,
        toggled: bool,
        disabled: bool,
    },
    Submenu {
        title: SharedString,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuMessage {
    Pressed(usize),
    Entered(usize),
    Left(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Menu {
    pub entries: Vec<MenuEntry>,
    /// The width of every row, or `None` for as wide as the widest needs.
    pub width: Option<f32>,
}

impl View for Menu {
    type Message = MenuMessage;

    fn render(&self, ui: &mut Ui<MenuMessage>, cx: &App) -> AnyElement {
        let theme = ui.theme();
        let component = &theme.background(theme.frosted_windows).component;
        let text = rgba(component.on);
        let mut menu = div()
            .flex()
            .flex_col()
            .p(px(1.0))
            .border_1()
            .border_color(rgba(component.divider))
            .rounded(px(theme.radius_s()[0]))
            .bg(rgba(component.base))
            .text_color(text)
            .when_some(self.width, |menu, width| menu.w(px(width)));

        for (index, entry) in self.entries.iter().enumerate() {
            let id = index as u32;
            let row = |ui: &Ui<MenuMessage>, enabled: bool| {
                let background = (enabled && ui.is_hovered(id)).then(|| {
                    rgba(if ui.is_pressed(id) {
                        component.pressed
                    } else {
                        component.hover
                    })
                });
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(16.0))
                    .py(px(8.0))
                    .whitespace_nowrap()
                    .when_some(background, |row, background| row.bg(background))
            };
            menu = match entry {
                MenuEntry::Separator => {
                    menu.child(div().h(px(1.0)).w_full().bg(rgba(component.divider)))
                }
                MenuEntry::Submenu { title } => {
                    let row = row(ui, true)
                        .child(div().w(px(16.0)))
                        .child(div().flex_1().child(title.clone()))
                        .child(icon("go-next-symbolic", px(16.0), text, cx));
                    menu.child(ui.region(
                        id,
                        Handlers {
                            enter: Some(MenuMessage::Entered(index)),
                            leave: Some(MenuMessage::Left(index)),
                            ..Default::default()
                        },
                        row,
                    ))
                }
                MenuEntry::Entry {
                    title,
                    shortcut,
                    toggled,
                    disabled,
                } => {
                    let mark = if *toggled {
                        icon(
                            "object-select-symbolic",
                            px(16.0),
                            rgba(theme.accent.base),
                            cx,
                        )
                    } else {
                        div().w(px(16.0)).into_any_element()
                    };
                    let row = row(ui, !*disabled)
                        .child(mark)
                        .child(
                            div()
                                .flex_1()
                                .when(*disabled, |title| title.text_color(alpha(text, 0.5)))
                                .child(title.clone()),
                        )
                        .child(div().w(px(16.0)))
                        .when_some(shortcut.clone(), |row, shortcut| {
                            row.child(div().text_color(alpha(text, 0.75)).child(shortcut))
                        });
                    let handlers = Handlers {
                        click: (!*disabled).then_some(MenuMessage::Pressed(index)),
                        ..Default::default()
                    };
                    menu.child(ui.region(id, handlers, row))
                }
            };
        }
        menu.into_any_element()
    }
}
