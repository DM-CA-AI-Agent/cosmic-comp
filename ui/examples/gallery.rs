//! Draws every view into PNG files, to look at without running the compositor:
//! `cargo run -p cosmic-comp-ui --example gallery -- <folder>`.

use std::{fs::File, io::BufWriter, path::Path, sync::Arc};

use cosmic_comp_ui::{Request, Theme, View, draw, views::*};

fn save<V: View>(
    folder: &Path,
    name: &str,
    theme: &Arc<Theme>,
    size: Option<(f32, f32)>,
    hovered: Option<u32>,
    view: V,
) -> anyhow::Result<()> {
    let frame = draw(Request {
        view,
        theme: theme.clone(),
        size,
        scale: 2.0,
        hovered,
        pressed: None,
    })
    .ok_or_else(|| anyhow::anyhow!("{name} was not drawn"))?;
    let mut rgba = frame.pixels;
    for pixel in rgba.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    let file = BufWriter::new(File::create(folder.join(format!("{name}.png")))?);
    let mut encoder = png::Encoder::new(file, frame.width, frame.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&rgba)?;
    println!("{name}: {:?}, {} regions", frame.size, frame.regions.len());
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let folder = std::env::args_os()
        .nth(1)
        .ok_or_else(|| anyhow::anyhow!("name the folder to write to"))?;
    let folder = Path::new(&folder);
    let theme = Arc::new(Theme::dark_default());

    save(
        folder,
        "header",
        &theme,
        Some((480.0, HEADER_HEIGHT)),
        Some(3),
        Header {
            title: "A window title".into(),
            focused: true,
            maximized: false,
            sharp_corners: false,
            minimize_button: true,
            maximize_button: true,
        },
    )?;
    let tabs = ["Terminal", "A much longer tab title than fits", "Files"]
        .map(|title| Tab {
            title: title.into(),
            app_id: "utilities-terminal".into(),
        })
        .to_vec();
    save(
        folder,
        "stack",
        &theme,
        Some((640.0, STACK_HEIGHT)),
        None,
        StackBar {
            tabs,
            active: 1,
            activated: true,
            group_focused: false,
            width: 640.0,
            scroll: 0.0,
            sharp_corners: false,
        },
    )?;
    let entry = |title: &str, shortcut: Option<&str>, toggled, disabled| MenuEntry::Entry {
        title: title.to_owned().into(),
        shortcut: shortcut.map(|shortcut| shortcut.to_owned().into()),
        toggled,
        disabled,
    };
    save(
        folder,
        "menu",
        &theme,
        None,
        Some(0),
        Menu {
            entries: vec![
                entry("Minimize", Some("Super+H"), false, false),
                entry("Maximize", Some("Super+M"), true, false),
                entry("Move", None, false, true),
                MenuEntry::Separator,
                MenuEntry::Submenu {
                    title: "Move to workspace".into(),
                },
                entry("Close", Some("Super+Q"), false, false),
            ],
            frosted: false,
        },
    )?;
    save(
        folder,
        "badge",
        &theme,
        None,
        None,
        Badge {
            icon: "window-stack-symbolic",
            label: "Stack windows".into(),
            frosted: false,
        },
    )?;
    save(
        folder,
        "resize-hint",
        &theme,
        None,
        None,
        ResizeHint {
            grow_shortcut: "Super+R".into(),
            grow: " to grow".into(),
            shrink_shortcut: "Super+Shift+R".into(),
            shrink: " to shrink".into(),
            frosted: false,
        },
    )?;
    save(
        folder,
        "zoom",
        &theme,
        None,
        Some(2),
        ZoomBar {
            level: "150%".into(),
            increment: "25%".into(),
            frosted: false,
        },
    )
}
