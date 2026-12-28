// SPDX-License-Identifier: GPL-3.0-only

//! The thread GPUI lives on.

use std::{
    borrow::Cow,
    cell::RefCell,
    panic::{AssertUnwindSafe, catch_unwind},
    rc::Rc,
    sync::{Arc, OnceLock, mpsc},
    thread,
};

use anyhow::{Context as _, Result};
use cosmic_theme::Theme;
use gpui::{
    AnyElement, AnyWindowHandle, AppContext as _, Application, ApplicationHandle, AssetSource,
    Bounds, Context, Empty, IntoElement, Point, Render, SharedString, Window, WindowBounds,
    WindowOptions, px, size,
};
use gpui_platform::EmbeddedPlatform;

use crate::{Region, Ui, View};

/// A surface larger than any decoration, to lay one out in before its size is known.
const MEASURE: (f32, f32) = (2048.0, 2048.0);

/// What to draw and how.
pub struct Request<V> {
    pub view: V,
    pub theme: Arc<Theme>,
    /// The logical size, or `None` for the size the view asks for.
    pub size: Option<(f32, f32)>,
    /// Device pixels per logical pixel.
    pub scale: f32,
    pub hovered: Option<u32>,
    pub pressed: Option<u32>,
}

/// A drawn view.
pub struct Frame<M> {
    /// Premultiplied BGRA, `width * height * 4` bytes, in rows from the top.
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// The logical size drawn.
    pub size: (f32, f32),
    pub regions: Vec<Region<M>>,
}

/// Draws a view, or returns `None` if it can't be drawn, which is logged.
///
/// Blocks until the drawing thread is done, and may be called from any thread.
pub fn draw<V: View>(request: Request<V>) -> Option<Frame<V::Message>> {
    let jobs = jobs()?;
    let (reply, frame) = mpsc::sync_channel(1);
    jobs.send(Box::new(move |host| {
        reply.send(host.draw(request)).ok();
    }))
    .ok()?;
    match frame.recv() {
        Ok(Ok(frame)) => Some(frame),
        Ok(Err(error)) => {
            tracing::warn!("could not draw part of the interface: {error:#}");
            None
        }
        Err(_) => {
            tracing::error!("drawing part of the interface failed");
            None
        }
    }
}

type Job = Box<dyn FnOnce(&mut Host) + Send>;

fn jobs() -> Option<&'static mpsc::Sender<Job>> {
    static JOBS: OnceLock<Option<mpsc::Sender<Job>>> = OnceLock::new();
    JOBS.get_or_init(|| {
        let (jobs, received) = mpsc::channel::<Job>();
        thread::Builder::new()
            .name("cosmic-comp-ui".into())
            .spawn(move || run(received))
            .map_err(|error| tracing::error!("no thread to draw the interface on: {error}"))
            .ok()?;
        Some(jobs)
    })
    .as_ref()
}

fn run(jobs: mpsc::Receiver<Job>) {
    let mut host = None;
    for job in jobs {
        if host.is_none() {
            // Tried again for the next job if it fails, as the GPU may come back.
            match catch_unwind(Host::new) {
                Ok(Ok(started)) => host = Some(started),
                Ok(Err(error)) => tracing::error!("could not start drawing: {error:#}"),
                Err(_) => tracing::error!("starting to draw panicked"),
            }
        }
        // Dropping the job closes its reply channel, which the caller sees.
        let Some(current) = host.as_mut() else {
            continue;
        };
        if catch_unwind(AssertUnwindSafe(|| job(current))).is_err() {
            // Its state can no longer be trusted. Forgotten, not dropped, as
            // dropping it could panic again.
            std::mem::forget(host.take());
        }
    }
}

type Element = Box<dyn FnMut(&gpui::App) -> AnyElement>;

struct Root(Option<Element>);

impl Render for Root {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.0.as_mut() {
            Some(element) => element(cx),
            None => Empty.into_any_element(),
        }
    }
}

struct Host {
    platform: EmbeddedPlatform,
    app: ApplicationHandle,
    window: AnyWindowHandle,
    root: gpui::Entity<Root>,
}

impl Host {
    fn new() -> Result<Self> {
        let platform = EmbeddedPlatform::new()?;
        let app = Application::with_platform(platform.platform())
            .with_assets(Files)
            .run_embedded(|_| {});
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                Point::default(),
                size(px(1.0), px(1.0)),
            ))),
            ..Default::default()
        };
        let mut root = None;
        let window = app
            .open_window(options, |_, cx| {
                let entity = cx.new(|_| Root(None));
                root = Some(entity.clone());
                entity
            })?
            .into();
        platform.dispatch_pending()?;
        Ok(Self {
            platform,
            app,
            window,
            root: root.context("the window has no root view")?,
        })
    }

    fn draw<V: View>(&mut self, request: Request<V>) -> Result<Frame<V::Message>> {
        let Request {
            view,
            theme,
            size: requested,
            scale,
            hovered,
            pressed,
        } = request;
        anyhow::ensure!(
            scale.is_finite() && scale > 0.0,
            "cannot draw at scale {scale}"
        );
        let regions = Rc::new(RefCell::new(Vec::new()));
        let content = Rc::new(RefCell::new(None));
        let element: Element = Box::new({
            let regions = regions.clone();
            let content = content.clone();
            move |cx| {
                regions.borrow_mut().clear();
                crate::style::set_icon_theme(&theme.icon_theme);
                let mut ui = Ui::new(theme.clone(), hovered, pressed, regions.clone());
                let drawn = view.render(&mut ui, cx);
                ui.root(drawn, requested.is_none(), content.clone())
            }
        });
        let root = self.root.clone();
        self.app.update(|cx| {
            root.update(cx, |root, cx| {
                root.0 = Some(element);
                cx.notify();
            })
        });

        let logical = match requested {
            Some(logical) => logical,
            None => {
                self.paint(MEASURE, scale)?;
                content.borrow().context("the view was not laid out")?
            }
        };
        let logical = (logical.0.ceil().max(1.0), logical.1.ceil().max(1.0));
        anyhow::ensure!(
            logical.0 * scale <= 8192.0 && logical.1 * scale <= 8192.0,
            "a {logical:?} surface at scale {scale} is too large"
        );
        self.paint(logical, scale)?;
        let image = self.app.update(|cx| {
            cx.update_window(self.window, |_, window, _| window.render_to_image())
        })??;
        self.platform.dispatch_pending()?;

        let width = image.size().width.0.try_into()?;
        let height = image.size().height.0.try_into()?;
        // Already premultiplied, as drawn onto a transparent target.
        let pixels = image.into_bytes();
        let regions = regions.take();
        Ok(Frame {
            pixels,
            width,
            height,
            size: logical,
            regions,
        })
    }

    fn paint(&mut self, logical: (f32, f32), scale: f32) -> Result<()> {
        self.app.update(|cx| {
            cx.update_window(self.window, |_, window, cx| {
                window.set_offscreen_surface(size(px(logical.0), px(logical.1)), scale, cx);
                window.draw(cx).clear(cx);
            })
        })
    }
}

/// Icons are loaded by their path. Reading them as assets, not as external
/// files, means they are in the first frame instead of arriving after it.
struct Files;

impl AssetSource for Files {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(Some(Cow::Owned(std::fs::read(path)?)))
    }

    fn list(&self, _: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
