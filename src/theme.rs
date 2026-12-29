// insert into the event loop, a watcher for the theme & theme mode for changes

// update a Arc<Mutex<Theme>> in the state on change of the theme and mark all interfaces for a redraw.

use std::sync::Arc;

use calloop::LoopHandle;
use cosmic_config::CosmicConfigEntry;
pub use cosmic_theme::Theme as CosmicTheme;
use cosmic_theme::{ThemeMode, palette};

use crate::state::State;

/// The user's COSMIC theme as one surface uses it.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    cosmic: Arc<CosmicTheme>,
    /// Whether what is behind the surface should be blurred through it.
    pub transparent: bool,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            cosmic: Arc::new(CosmicTheme::dark_default()),
            transparent: false,
        }
    }
}

impl Theme {
    /// The dark or light theme, whichever the user has chosen.
    pub fn system_preference() -> Self {
        let dark = ThemeMode::config()
            .ok()
            .and_then(|config| ThemeMode::is_dark(&config).ok())
            .unwrap_or(true);
        Theme {
            cosmic: Arc::new(load(dark)),
            transparent: false,
        }
    }

    pub fn cosmic(&self) -> &CosmicTheme {
        &self.cosmic
    }
}

/// Loads the user's dark or light theme. If any setting is broken the whole
/// default theme is used, so that colours stay consistent. Settings that were
/// never written are not errors.
fn load(dark: bool) -> CosmicTheme {
    let config = if dark {
        CosmicTheme::dark_config()
    } else {
        CosmicTheme::light_config()
    };
    choose_theme(
        dark,
        config.map_err(|error| vec![error]).and_then(|config| {
            CosmicTheme::get_entry(&config).or_else(|(errors, partial)| {
                if errors.iter().any(cosmic_config::Error::is_err) {
                    Err(errors)
                } else {
                    Ok(partial)
                }
            })
        }),
    )
}

fn choose_theme(dark: bool, loaded: Result<CosmicTheme, Vec<cosmic_config::Error>>) -> CosmicTheme {
    match loaded {
        // A theme that was never saved is filled in from the dark default.
        Ok(theme) if theme.is_dark == dark => return theme,
        Ok(_) => {}
        Err(errors) => {
            tracing::warn!(
                ?errors,
                "using the default theme, could not load the user's"
            )
        }
    }
    if dark {
        CosmicTheme::dark_default()
    } else {
        CosmicTheme::light_default()
    }
}

pub(crate) fn _group_color(theme: &CosmicTheme) -> [f32; 3] {
    let neutral_8 = theme.palette.neutral_8;
    [neutral_8.red, neutral_8.green, neutral_8.blue]
}

pub(crate) fn active_window_hint(theme: &CosmicTheme) -> palette::Srgba {
    if let Some(hint) = theme.window_hint {
        palette::Srgba::from(hint)
    } else {
        theme.accent_color()
    }
}

pub fn watch_theme(handle: LoopHandle<'_, State>) -> Result<(), cosmic_config::Error> {
    let (ping_tx, ping_rx) = calloop::ping::make_ping().unwrap();
    let config_mode_helper = ThemeMode::config()?;
    let config_dark_helper = CosmicTheme::dark_config()?;
    let config_light_helper = CosmicTheme::light_config()?;

    if let Err(e) = handle.insert_source(ping_rx, move |_, _, state| {
        let new_theme = Theme::system_preference();

        let cursor_theme_changed =
            state.common.theme.cosmic().cursor_theme != new_theme.cosmic().cursor_theme;
        let icon_theme_changed =
            state.common.theme.cosmic().icon_theme != new_theme.cosmic().icon_theme;

        if state.common.theme != new_theme {
            state.common.theme = new_theme;
            let theme = state.common.theme.clone();
            let mut workspace_guard = state.common.workspace_state.update();
            state.common.shell.write().set_theme(
                theme,
                &state.common.xdg_activation_state,
                &mut workspace_guard,
            );
        }

        if cursor_theme_changed {
            crate::backend::render::cursor::reload_cursors(state);
        }

        if icon_theme_changed {
            state.common.update_xwayland_settings();
        }
    }) {
        tracing::error!("{e}");
    };

    let ping_tx_clone = ping_tx.clone();
    let theme_watcher_mode = config_mode_helper.watch(move |_, _keys| {
        ping_tx_clone.ping();
    })?;
    let ping_tx_clone = ping_tx.clone();
    let theme_watcher_light = config_light_helper.watch(move |_, _keys| {
        ping_tx_clone.ping();
    })?;
    let theme_watcher_dark = config_dark_helper.watch(move |_, _keys| {
        ping_tx.ping();
    })?;

    std::mem::forget(theme_watcher_dark);
    std::mem::forget(theme_watcher_light);
    std::mem::forget(theme_watcher_mode);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_theme_falls_back_to_the_whole_default() {
        let broken = cosmic_config::Error::NoConfigDirectory;
        assert_eq!(
            choose_theme(false, Err(vec![broken])),
            CosmicTheme::light_default()
        );
    }

    #[test]
    fn a_light_theme_that_was_never_saved_is_still_light() {
        let filled_in_from_dark = CosmicTheme::dark_default();
        assert!(!choose_theme(false, Ok(filled_in_from_dark)).is_dark);
    }
}
