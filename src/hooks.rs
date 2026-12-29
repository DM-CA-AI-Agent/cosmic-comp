// SPDX-License-Identifier: GPL-3.0-only

use crate::shell::element::stack::{
    CosmicStackInternal, DefaultDecorations as DefaultStackDecorations,
};
use crate::shell::element::window::{
    CosmicWindowInternal, DefaultDecorations as DefaultWindowDecorations,
};
use cosmic_comp_ui::views::{Header, StackBar};
use std::sync::{Arc, OnceLock};

/// An _unstable_ interface to customize cosmic-comp at compile-time by providing
/// hooks to be run in specific code paths.
#[derive(Default, Debug, Clone)]
pub struct Hooks {
    pub window_decorations:
        Option<Arc<dyn Decorations<CosmicWindowInternal, Header> + Send + Sync>>,
    pub stack_decorations:
        Option<Arc<dyn Decorations<CosmicStackInternal, StackBar> + Send + Sync>>,
}

pub static HOOKS: OnceLock<Hooks> = OnceLock::new();

pub trait Decorations<Internal, View>: std::fmt::Debug {
    fn view(&self, state: &Internal) -> View;
}

impl Decorations<CosmicWindowInternal, Header>
    for Option<Arc<dyn Decorations<CosmicWindowInternal, Header> + Send + Sync>>
{
    fn view(&self, window: &CosmicWindowInternal) -> Header {
        match self {
            None => DefaultWindowDecorations.view(window),
            Some(deco) => deco.view(window),
        }
    }
}

impl Decorations<CosmicStackInternal, StackBar>
    for Option<Arc<dyn Decorations<CosmicStackInternal, StackBar> + Send + Sync>>
{
    fn view(&self, window: &CosmicStackInternal) -> StackBar {
        match self {
            None => DefaultStackDecorations.view(window),
            Some(deco) => deco.view(window),
        }
    }
}
