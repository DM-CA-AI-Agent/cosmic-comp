// SPDX-License-Identifier: GPL-3.0-only

//! What the compositor draws. Each view is plain data that renders itself.

mod header;
mod indicators;
mod menu;
mod stack;
mod zoom;

use std::{cell::RefCell, rc::Rc, sync::Arc};

use cosmic_theme::Theme;
use gpui::{AnyElement, App, Div, SharedString, canvas, div, prelude::*, px};

use crate::{Handlers, Rect, Region, style::rgba};

pub use header::{HEADER_HEIGHT, Header, HeaderMessage};
pub use indicators::{Arrow, Badge, ResizeHint};
pub use menu::{Menu, MenuEntry, MenuMessage};
pub use stack::{STACK_HEIGHT, StackBar, StackMessage, Tab};
pub use zoom::{ZoomBar, ZoomBarMessage};

/// Something the compositor draws.
pub trait View: Clone + PartialEq + Send + 'static {
    type Message: Clone + std::fmt::Debug + Send + 'static;

    fn render(&self, ui: &mut Ui<Self::Message>, cx: &App) -> AnyElement;
}

/// What a view draws with: the theme, the pointer and the regions it reports.
pub struct Ui<M> {
    theme: Arc<Theme>,
    hovered: Option<u32>,
    pressed: Option<u32>,
    regions: Rc<RefCell<Vec<Region<M>>>>,
}

impl<M: Clone + 'static> Ui<M> {
    pub(crate) fn new(
        theme: Arc<Theme>,
        hovered: Option<u32>,
        pressed: Option<u32>,
        regions: Rc<RefCell<Vec<Region<M>>>>,
    ) -> Self {
        Self {
            theme,
            hovered,
            pressed,
            regions,
        }
    }

    pub fn theme(&self) -> Arc<Theme> {
        self.theme.clone()
    }

    pub fn is_hovered(&self, id: u32) -> bool {
        self.hovered == Some(id)
    }

    pub fn is_pressed(&self, id: u32) -> bool {
        self.pressed == Some(id) && self.is_hovered(id)
    }

    /// Makes `element` react to the pointer.
    pub fn region(&mut self, id: u32, handlers: Handlers<M>, element: Div) -> Div {
        let regions = self.regions.clone();
        element.relative().child(
            canvas(
                move |bounds, _, _| {
                    regions.borrow_mut().push(Region {
                        id,
                        bounds: Rect {
                            x: bounds.origin.x.into(),
                            y: bounds.origin.y.into(),
                            width: bounds.size.width.into(),
                            height: bounds.size.height.into(),
                        },
                        handlers: handlers.clone(),
                    })
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        )
    }

    /// Wraps the whole view, setting its font and, when measuring, noting its size.
    pub(crate) fn root(
        &self,
        content: AnyElement,
        measure: bool,
        size: Rc<RefCell<Option<(f32, f32)>>>,
    ) -> AnyElement {
        let root = div()
            .flex()
            .flex_col()
            .font_family(SharedString::from(self.theme.font.family.clone()))
            .text_size(px(14.0))
            .line_height(px(21.0))
            .text_color(rgba(self.theme.on_bg_color()));
        if !measure {
            return root.size_full().child(content).into_any_element();
        }
        root.size_full()
            .items_start()
            .child(
                div().relative().flex().flex_col().child(content).child(
                    canvas(
                        move |bounds, _, _| {
                            *size.borrow_mut() =
                                Some((bounds.size.width.into(), bounds.size.height.into()))
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                ),
            )
            .into_any_element()
    }
}
