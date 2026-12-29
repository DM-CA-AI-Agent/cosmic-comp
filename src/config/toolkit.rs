// SPDX-License-Identifier: GPL-3.0-only

//! The toolkit settings (`com.system76.CosmicTk`) the compositor reads.

use std::sync::RwLock;

use cosmic_config::{CosmicConfigEntry, cosmic_config_derive::CosmicConfigEntry};

pub const ID: &str = "com.system76.CosmicTk";

#[derive(Clone, CosmicConfigEntry, Debug, Eq, PartialEq)]
#[version = 1]
pub struct CosmicTk {
    /// Show a minimize button in window headers.
    pub show_minimize: bool,
    /// Show a maximize button in window headers.
    pub show_maximize: bool,
}

impl Default for CosmicTk {
    fn default() -> Self {
        CosmicTk {
            show_minimize: true,
            show_maximize: true,
        }
    }
}

/// The settings in use.
pub static COSMIC_TK: RwLock<CosmicTk> = RwLock::new(CosmicTk {
    show_minimize: true,
    show_maximize: true,
});
