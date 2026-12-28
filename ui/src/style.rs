// SPDX-License-Identifier: GPL-3.0-only

use std::{
    cell::RefCell,
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex, PoisonError},
};

use cosmic_theme::{Theme, palette::Srgba};
use gpui::{AnyElement, App, Pixels, RenderImage, Rgba, SharedString, img, prelude::*, svg};

pub(crate) fn rgba(color: Srgba) -> Rgba {
    Rgba {
        r: color.red,
        g: color.green,
        b: color.blue,
        a: color.alpha,
    }
}

pub(crate) fn alpha(mut color: Rgba, factor: f32) -> Rgba {
    color.a *= factor;
    color
}

/// `color`, see through when the theme frosts what is behind it.
pub(crate) fn frosted(mut color: Srgba, theme: &Theme, frost: bool) -> Rgba {
    if frost {
        color.alpha = theme.alpha_map.blurred_alpha(theme.frosted);
    }
    rgba(color)
}

#[derive(Clone)]
enum Icon {
    /// An SVG drawn in one colour, by its path.
    Symbolic(SharedString),
    Image(Arc<RenderImage>),
    Missing,
}

thread_local! {
    static ICON_THEME: RefCell<String> = RefCell::new("Cosmic".to_owned());
}

/// Looks up icons in the theme `name` from here on.
pub(crate) fn set_icon_theme(name: &str) {
    ICON_THEME.with_borrow_mut(|theme| name.clone_into(theme));
}

/// Finds and reads the icon `name` in the user's icon theme. Done once per theme
/// and name.
fn load(name: &str, cx: &App) -> Icon {
    static LOADED: Mutex<Option<HashMap<(String, String), Icon>>> = Mutex::new(None);
    let theme = ICON_THEME.with_borrow(String::clone);
    let mut loaded = LOADED.lock().unwrap_or_else(PoisonError::into_inner);
    loaded
        .get_or_insert_default()
        .entry((theme.clone(), name.to_owned()))
        .or_insert_with(|| {
            let find = |theme: &str| {
                cosmic_freedesktop_icons::lookup(name)
                    .with_theme(theme)
                    .with_size(64)
                    .find()
            };
            let Some(path) = find(&theme).or_else(|| find("Cosmic")) else {
                return Icon::Missing;
            };
            if name.ends_with("-symbolic") && path.extension().is_some_and(|ext| ext == "svg") {
                return Icon::Symbolic(path.to_string_lossy().into_owned().into());
            }
            read_image(&path, cx).map_or(Icon::Missing, Icon::Image)
        })
        .clone()
}

fn read_image(path: &Path, cx: &App) -> Option<Arc<RenderImage>> {
    let bytes = std::fs::read(path).ok()?;
    if path.extension().is_some_and(|ext| ext == "svg") {
        return cx.svg_renderer().render_single_frame(&bytes, 1.0).ok();
    }
    let mut pixels = image::load_from_memory(&bytes).ok()?.into_rgba8();
    // GPUI's renderers take BGRA.
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
}

/// The icon `name`, in `color` if it is symbolic. Empty space if the icon theme
/// has no such icon.
pub(crate) fn icon(name: &str, size: Pixels, color: Rgba, cx: &App) -> AnyElement {
    match load(name, cx) {
        Icon::Symbolic(path) => svg()
            .path(path)
            .size(size)
            .flex_none()
            .text_color(color)
            .into_any_element(),
        Icon::Image(image) => img(image).size(size).flex_none().into_any_element(),
        Icon::Missing => gpui::div().size(size).flex_none().into_any_element(),
    }
}
