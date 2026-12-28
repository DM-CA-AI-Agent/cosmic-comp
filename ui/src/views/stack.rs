// SPDX-License-Identifier: GPL-3.0-only

//! The tab bar of a stack of windows.

use gpui::{AnyElement, App, FontWeight, SharedString, div, prelude::*, px};

use crate::{
    Handlers, Ui, View,
    style::{alpha, frosted, icon, rgba},
};

pub const STACK_HEIGHT: f32 = 24.0;
/// The drag handles at either end.
const HANDLE: f32 = 64.0;
const MIN_TAB: f32 = 38.0;
const MIN_ACTIVE_TAB: f32 = 140.0;
/// Narrower tabs leave out their close button, then their title.
const CLOSE_BREAKPOINT: f32 = 125.0;
const TITLE_BREAKPOINT: f32 = 44.0;

const LEADING: u32 = 0;
const TRAILING: u32 = 1;
const STRIP: u32 = 2;
/// Each tab has two regions from here on: itself and its close button.
const TABS: u32 = 16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StackMessage {
    Drag,
    Menu,
    /// The button went down on a tab, which may start dragging it out.
    Pressed(usize),
    Activate(usize),
    TabMenu(usize),
    Close(usize),
    Scroll(f32),
}

#[derive(Clone, Debug)]
pub struct Tab {
    pub title: SharedString,
    pub app_id: SharedString,
}

#[derive(Clone, Debug)]
pub struct StackBar {
    pub tabs: Vec<Tab>,
    pub active: usize,
    /// Whether the active window has keyboard focus.
    pub activated: bool,
    pub group_focused: bool,
    /// The width of the whole bar, which decides how wide the tabs are.
    pub width: f32,
    /// How far the tabs are scrolled, from [`StackBar::scroll_to`] or the wheel.
    pub scroll: f32,
    pub sharp_corners: bool,
}

impl StackBar {
    fn tab_widths(&self) -> (f32, f32) {
        let room = (self.width - 2.0 * HANDLE).max(0.0);
        let count = self.tabs.len().max(1) as f32;
        let even = room / count;
        if even >= MIN_ACTIVE_TAB {
            return (even, even);
        }
        let others = (room - MIN_ACTIVE_TAB) / (count - 1.0).max(1.0);
        (MIN_ACTIVE_TAB, others.max(MIN_TAB))
    }

    /// The furthest the tabs can scroll.
    pub fn max_scroll(&self) -> f32 {
        let (active, other) = self.tab_widths();
        let content = active + other * self.tabs.len().saturating_sub(1) as f32;
        (content - (self.width - 2.0 * HANDLE)).max(0.0)
    }

    /// The scroll position closest to the current one that shows `index`.
    pub fn scroll_to(&self, index: usize) -> f32 {
        let (active, other) = self.tab_widths();
        let before = index.min(self.tabs.len().saturating_sub(1));
        let start = if index > self.active {
            active + other * before.saturating_sub(1) as f32
        } else {
            other * before as f32
        };
        let width = if index == self.active { active } else { other };
        let room = (self.width - 2.0 * HANDLE).max(0.0);
        self.scroll
            .clamp((start + width - room).min(start), start)
            .clamp(0.0, self.max_scroll())
    }
}

impl View for StackBar {
    type Message = StackMessage;

    fn render(&self, ui: &mut Ui<StackMessage>, cx: &App) -> AnyElement {
        let theme = ui.theme();
        let frost = theme.frosted_windows;
        let background = if self.group_focused {
            theme.accent_color()
        } else {
            theme.primary_container_color()
        };
        let on = rgba(theme.background(frost).on);
        let handle_icon = if self.group_focused {
            rgba(if theme.is_dark {
                cosmic_theme::palette::Srgba::new(0.0, 0.0, 0.0, 1.0)
            } else {
                cosmic_theme::palette::Srgba::new(1.0, 1.0, 1.0, 1.0)
            })
        } else {
            on
        };
        let radius = if self.sharp_corners {
            0.0
        } else {
            let radius = theme.radius_s()[0];
            if radius < 4.0 { radius } else { radius + 4.0 }
        };
        let handle = || Handlers {
            press: Some(StackMessage::Drag),
            right_press: Some(StackMessage::Menu),
            ..Default::default()
        };
        let end = || {
            div()
                .w(px(HANDLE))
                .h_full()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
        };

        let leading = ui.region(
            LEADING,
            handle(),
            end().child(icon("window-stack-symbolic", px(16.0), handle_icon, cx)),
        );
        let trailing = ui.region(TRAILING, handle(), end());

        let (active_width, other_width) = self.tab_widths();
        let scroll = self.scroll.clamp(0.0, self.max_scroll());
        let mut tabs = div().absolute().top_0().left(px(-scroll)).h_full().flex();
        for (index, tab) in self.tabs.iter().enumerate() {
            let active = index == self.active;
            let width = if active { active_width } else { other_width };
            let id = TABS + 2 * index as u32;
            let close_id = id + 1;
            let primary = &theme.primary(frost).component;
            let (tab_background, tab_text) = match (active, self.activated) {
                (true, true) => (
                    Some(frosted(primary.selected, &theme, frost)),
                    rgba(theme.accent_text_color()),
                ),
                (true, false) => (Some(frosted(primary.base, &theme, frost)), on),
                (false, _) if ui.is_hovered(id) || ui.is_hovered(close_id) => {
                    (Some(rgba(primary.hover)), on)
                }
                (false, _) => (None, on),
            };
            let element = div()
                .w(px(width))
                .h_full()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(8.0))
                .overflow_hidden()
                .text_color(tab_text)
                .when_some(tab_background, |tab, color| tab.bg(color))
                .child(
                    div()
                        .w(px(4.0))
                        .h_full()
                        .py(px(4.0))
                        .child(div().ml_auto().w(px(1.0)).h_full().bg(alpha(on, 0.2))),
                )
                .child(
                    div()
                        .px(px(4.0))
                        .child(icon(&tab.app_id, px(16.0), tab_text, cx)),
                )
                .when(width >= TITLE_BREAKPOINT, |element| {
                    element.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .when(active, |title| title.font_weight(FontWeight::SEMIBOLD))
                            .child(tab.title.clone()),
                    )
                });
            let mut element = ui.region(
                id,
                Handlers {
                    press: Some(StackMessage::Pressed(index)),
                    click: Some(StackMessage::Activate(index)),
                    middle_click: Some(StackMessage::Close(index)),
                    right_press: Some(StackMessage::TabMenu(index)),
                    ..Default::default()
                },
                element,
            );
            if width >= CLOSE_BREAKPOINT {
                let close = div()
                    .flex_shrink_0()
                    .mr(px(4.0))
                    .rounded_full()
                    .when(ui.is_hovered(close_id), |close| {
                        close.bg(rgba(theme.icon_button.hover))
                    })
                    .child(icon("window-close-symbolic", px(16.0), tab_text, cx));
                element = element.child(ui.region(
                    close_id,
                    Handlers {
                        click: Some(StackMessage::Close(index)),
                        ..Default::default()
                    },
                    close,
                ));
            }
            tabs = tabs.child(element);
        }
        let strip = ui.region(
            STRIP,
            Handlers {
                scroll: Some(StackMessage::Scroll),
                ..Default::default()
            },
            div().flex_1().min_w_0().h_full().overflow_hidden(),
        );

        div()
            .w_full()
            .h(px(STACK_HEIGHT))
            .relative()
            .flex()
            .rounded_t(px(radius))
            .bg(frosted(background, &theme, frost))
            .text_color(on)
            .child(leading)
            .child(strip.child(tabs))
            .child(trailing)
            // A line under the bar, which marks a focused group.
            .when(self.group_focused, |bar| {
                bar.child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .w_full()
                        .h(px(1.0))
                        .bg(rgba(theme.accent_color())),
                )
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(tabs: usize, active: usize, width: f32) -> StackBar {
        StackBar {
            tabs: (0..tabs)
                .map(|_| Tab {
                    title: "tab".into(),
                    app_id: "app".into(),
                })
                .collect(),
            active,
            activated: true,
            group_focused: false,
            width,
            scroll: 0.0,
            sharp_corners: false,
        }
    }

    #[test]
    fn tabs_share_the_room_and_the_active_one_stays_readable() {
        assert_eq!(bar(2, 0, 528.0).tab_widths(), (200.0, 200.0));
        assert_eq!(bar(5, 0, 428.0).tab_widths(), (140.0, 40.0));
        assert_eq!(bar(5, 0, 428.0).max_scroll(), 0.0);
    }

    #[test]
    fn scrolling_reveals_a_tab_and_stays_in_range() {
        // Room for 300, and 140 + 9 * 38 = 482 of tabs.
        let mut bar = bar(10, 0, 428.0);
        assert_eq!(bar.max_scroll(), 182.0);
        assert_eq!(bar.scroll_to(9), 182.0);
        bar.scroll = 182.0;
        assert_eq!(bar.scroll_to(0), 0.0);
    }
}
