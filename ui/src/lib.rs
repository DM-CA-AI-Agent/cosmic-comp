// SPDX-License-Identifier: GPL-3.0-only

//! The compositor's own window headers, tab bars and menus, drawn with GPUI.
//!
//! GPUI runs on a thread of its own and draws off screen, so the compositor's
//! render threads only ever handle finished pixels, and a fault in drawing
//! costs a decoration rather than the session.

mod host;
mod pointer;
mod style;
pub mod views;

pub use cosmic_theme::Theme;
pub use host::{Frame, Request, draw};
pub use pointer::{Button, Handlers, Pointer, Rect, Region};
pub use views::{Ui, View};
