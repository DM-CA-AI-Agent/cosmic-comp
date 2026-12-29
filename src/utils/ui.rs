// SPDX-License-Identifier: GPL-3.0-only

//! The compositor's own interface elements: what they draw, and the input they take.
//!
//! An element is a [`Program`] whose [`View`] is drawn by `cosmic-comp-ui`. A
//! new frame is drawn when the view, the theme, the size or the pointer changes,
//! which is found out when the element is next rendered.

use std::{
    collections::{HashMap, HashSet},
    fmt,
    hash::{Hash, Hasher},
    sync::{Arc, Mutex},
    time::Instant,
};

use crate::theme::Theme;
use cosmic_comp_ui::{Button, Pointer, Request, View, draw};
use ordered_float::OrderedFloat;
use smithay::{
    backend::{
        allocator::Fourcc,
        input::{ButtonState, InputTime, KeyState, TabletToolDescriptor},
        renderer::{
            ImportMem,
            element::{
                Kind,
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
            },
        },
    },
    desktop::space::{RenderZindex, SpaceElement},
    input::{
        Seat,
        keyboard::{KeyboardTarget, KeysymHandle, ModifiersState},
        pointer::{
            AxisFrame as PointerAxisFrame, ButtonEvent as PointerButtonEvent,
            GestureHoldBeginEvent, GestureHoldEndEvent, GesturePinchBeginEvent,
            GesturePinchEndEvent, GesturePinchUpdateEvent, GestureSwipeBeginEvent,
            GestureSwipeEndEvent, GestureSwipeUpdateEvent, MotionEvent as PointerMotionEvent,
            PointerTarget, RelativeMotionEvent,
        },
        tablet::{
            Tablet,
            tool::{
                AxisFrame as ToolAxisFrame, ButtonEvent as ToolButtonEvent,
                DownEvent as ToolDownEvent, MotionEvent as ToolMotionEvent, TabletToolTarget,
                UpEvent as ToolUpEvent,
            },
        },
        touch::{
            DownEvent as TouchDownEvent, FrameMarker, MotionEvent as TouchMotionEvent,
            OrientationEvent, ShapeEvent, TouchTarget, UpEvent as TouchUpEvent,
        },
    },
    output::Output,
    reexports::calloop::LoopHandle,
    render_elements,
    utils::{
        Buffer as BufferCoords, IsAlive, Logical, Physical, Point, Rectangle, Scale, Serial, Size,
        Transform,
    },
};

use crate::backend::render::{
    element::AsGlowRenderer,
    wayland::blur_effect::{BlurElement, BlurState},
};

pub use cosmic_comp_ui::Rect;

/// The seat that last used an element, and the serial of what it did.
pub type LastSeat = Option<(Seat<crate::state::State>, Serial)>;

/// The messages a program's view sends.
pub type Message<P> = <<P as Program>::View as View>::Message;

pub trait Program {
    type View: View;

    /// What to draw, or `None` to draw nothing.
    fn view(&self) -> Option<Self::View>;

    /// Acts on a message from the view. `under` is the part of the view the
    /// pointer is over.
    fn update(
        &mut self,
        message: Message<Self>,
        under: Option<Rect>,
        loop_handle: &LoopHandle<'static, crate::state::State>,
        last_seat: Option<&(Seat<crate::state::State>, Serial)>,
    ) {
        let _ = (message, under, loop_handle, last_seat);
    }
}

/// What a frame was drawn from. A different one needs a new frame.
#[derive(Clone, PartialEq)]
struct Drawn<V> {
    view: V,
    theme: Arc<cosmic_comp_ui::Theme>,
    size: (i32, i32),
    hovered: Option<u32>,
    pressed: Option<u32>,
}

struct Buffer<V> {
    drawn: Drawn<V>,
    /// Empty if the view could not be drawn.
    pixels: Option<MemoryRenderBuffer>,
    size: Size<i32, BufferCoords>,
}

pub(crate) struct UiElementInternal<P: Program + Send + 'static> {
    program: P,

    additional_scale: f64,
    outputs: HashSet<Output>,
    buffers: HashMap<OrderedFloat<f64>, Buffer<P::View>>,
    blur: BlurState,

    size: Size<i32, Logical>,
    theme: Theme,
    /// The theme again, shared with each request to draw.
    colors: Arc<cosmic_comp_ui::Theme>,

    pointer: Pointer<Message<P>>,
    last_seat: LastSeat,
    touch: Option<i32>,
    last_touch_frame: Option<FrameMarker>,
    last_tablet_serial: Option<Serial>,
    created: Instant,

    handle: LoopHandle<'static, crate::state::State>,
}

pub struct UiElement<P: Program + Send + 'static>(pub(crate) Arc<Mutex<UiElementInternal<P>>>);

// SAFETY: It is not, we need to make sure we never move this into another thread and drop it there,
//  as on drop it could trigger RefCells in calloop.
unsafe impl<P: Program + Send + 'static> Send for UiElementInternal<P> {}

impl<P: Program + Send + 'static> fmt::Debug for UiElement<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let internal = self.0.lock().unwrap();
        f.debug_struct("UiElement")
            .field("size", &internal.size)
            .field("additional_scale", &internal.additional_scale)
            .finish_non_exhaustive()
    }
}

impl<P: Program + Send + 'static> Clone for UiElement<P> {
    fn clone(&self) -> Self {
        UiElement(self.0.clone())
    }
}

impl<P: Program + Send + 'static> PartialEq for UiElement<P> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl<P: Program + Send + 'static> Eq for UiElement<P> {}

impl<P: Program + Send + 'static> Hash for UiElement<P> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (Arc::as_ptr(&self.0) as usize).hash(state)
    }
}

impl<P: Program + Send + 'static> UiElement<P> {
    pub fn new(
        program: P,
        size: impl Into<Size<i32, Logical>>,
        handle: LoopHandle<'static, crate::state::State>,
        theme: Theme,
    ) -> UiElement<P> {
        let colors = Arc::new(theme.cosmic().clone());
        UiElement(Arc::new(Mutex::new(UiElementInternal {
            program,
            additional_scale: 1.0,
            outputs: HashSet::new(),
            buffers: HashMap::new(),
            blur: BlurState::default(),
            size: size.into(),
            theme,
            colors,
            pointer: Pointer::default(),
            last_seat: None,
            touch: None,
            last_touch_frame: None,
            last_tablet_serial: None,
            created: Instant::now(),
            handle,
        })))
    }

    pub fn with_program<R>(&self, func: impl FnOnce(&mut P) -> R) -> R {
        let mut internal = self.0.lock().unwrap();
        func(&mut internal.program)
    }

    /// The size the view asks for.
    pub fn minimum_size(&self) -> Size<i32, Logical> {
        let (view, theme) = {
            let internal = self.0.lock().unwrap();
            (internal.program.view(), internal.colors.clone())
        };
        view.and_then(|view| {
            draw(Request {
                view,
                theme,
                size: None,
                scale: 1.0,
                hovered: None,
                pressed: None,
            })
        })
        .map(|frame| Size::from((frame.size.0 as i32, frame.size.1 as i32)))
        .unwrap_or_default()
    }

    pub fn loop_handle(&self) -> LoopHandle<'static, crate::state::State> {
        self.0.lock().unwrap().handle.clone()
    }

    pub fn resize(&self, size: Size<i32, Logical>) {
        self.0.lock().unwrap().size = size;
    }

    pub fn set_additional_scale(&self, scale: f64) {
        self.0.lock().unwrap().additional_scale = scale;
    }

    pub fn with_theme<R: 'static>(&self, f: impl FnOnce(&Theme) -> R) -> R {
        let guard = self.0.lock().unwrap();
        f(&guard.theme)
    }

    pub fn set_theme(&self, theme: Theme) {
        let mut guard = self.0.lock().unwrap();
        guard.colors = Arc::new(theme.cosmic().clone());
        guard.theme = theme;
    }

    pub fn current_size(&self) -> Size<i32, Logical> {
        let internal = self.0.lock().unwrap();
        internal
            .size
            .to_f64()
            .upscale(internal.additional_scale)
            .to_i32_round()
    }
}

impl<P: Program + Send + Clone + 'static> UiElement<P> {
    pub fn deep_clone(&self) -> Self {
        let internal = self.0.lock().unwrap();
        let clone = UiElement::new(
            internal.program.clone(),
            internal.size,
            internal.handle.clone(),
            internal.theme.clone(),
        );
        {
            let mut copy = clone.0.lock().unwrap();
            copy.additional_scale = internal.additional_scale;
            copy.outputs = internal.outputs.clone();
        }
        clone
    }
}

impl<P: Program + Send + 'static> UiElementInternal<P> {
    fn dispatch(&mut self, messages: Vec<Message<P>>) {
        let under = self.pointer.hovered().and_then(|id| {
            self.pointer
                .regions()
                .iter()
                .find(|region| region.id == id)
                .map(|region| region.bounds)
        });
        for message in messages {
            self.program
                .update(message, under, &self.handle, self.last_seat.as_ref());
        }
    }

    fn motion(&mut self, location: Point<f64, Logical>) {
        let location = location.downscale(self.additional_scale);
        let messages = self.pointer.motion((location.x as f32, location.y as f32));
        self.dispatch(messages);
    }

    fn leave(&mut self) {
        let messages = self.pointer.leave();
        self.dispatch(messages);
    }

    fn button(&mut self, button: Button, state: ButtonState) {
        let messages = match state {
            ButtonState::Pressed => {
                let time = self.created.elapsed().as_millis() as u64;
                self.pointer.press(button, time)
            }
            ButtonState::Released => self.pointer.release(button),
        };
        self.dispatch(messages);
    }

    fn remember(&mut self, seat: &Seat<crate::state::State>, serial: Serial) {
        self.last_seat = Some((seat.clone(), serial));
    }

    /// The frame for `scale`, drawn now if anything it shows has changed.
    #[profiling::function]
    fn frame(&mut self, scale: f64) -> Option<&Buffer<P::View>> {
        if self.size.w <= 0 || self.size.h <= 0 {
            return None;
        }
        let drawn = Drawn {
            view: self.program.view()?,
            theme: self.colors.clone(),
            size: (self.size.w, self.size.h),
            hovered: self.pointer.hovered(),
            pressed: self.pointer.pressed(),
        };
        let key = OrderedFloat(scale);
        if self
            .buffers
            .get(&key)
            .is_none_or(|buffer| buffer.drawn != drawn)
        {
            let frame = draw(Request {
                view: drawn.view.clone(),
                theme: drawn.theme.clone(),
                size: Some((drawn.size.0 as f32, drawn.size.1 as f32)),
                scale: scale as f32,
                hovered: drawn.hovered,
                pressed: drawn.pressed,
            });
            let (pixels, size) = match frame {
                Some(frame) => {
                    self.pointer.set_regions(frame.regions);
                    let size = Size::from((frame.width as i32, frame.height as i32));
                    let pixels = MemoryRenderBuffer::from_slice(
                        &frame.pixels,
                        Fourcc::Argb8888,
                        size,
                        1,
                        Transform::Normal,
                        None,
                    );
                    (Some(pixels), size)
                }
                None => (None, Size::default()),
            };
            self.buffers.insert(
                key,
                Buffer {
                    drawn,
                    pixels,
                    size,
                },
            );
        }
        self.buffers.get(&key)
    }
}

impl<P: Program + Send + 'static> TabletToolTarget<crate::state::State> for UiElement<P> {
    fn proximity_in(
        &self,
        seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        _tool_descriptor: &TabletToolDescriptor,
        _tablet: &Tablet,
        serial: Serial,
    ) {
        let mut internal = self.0.lock().unwrap();
        internal.last_tablet_serial = Some(serial);
        internal.remember(seat, serial);
    }

    fn proximity_out(
        &self,
        _seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        _tool_descriptor: &TabletToolDescriptor,
    ) {
        self.0.lock().unwrap().leave();
    }

    fn down(
        &self,
        seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        _tool_descriptor: &TabletToolDescriptor,
        event: &ToolDownEvent,
    ) {
        let mut internal = self.0.lock().unwrap();
        internal.last_tablet_serial = Some(event.serial);
        internal.remember(seat, event.serial);
        internal.button(Button::Left, ButtonState::Pressed);
    }

    fn up(
        &self,
        seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        _tool_descriptor: &TabletToolDescriptor,
        _event: &ToolUpEvent,
    ) {
        let mut internal = self.0.lock().unwrap();
        if let Some(serial) = internal.last_tablet_serial {
            internal.remember(seat, serial);
        }
        internal.button(Button::Left, ButtonState::Released);
    }

    fn motion(
        &self,
        seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        _tool_descriptor: &TabletToolDescriptor,
        event: &ToolMotionEvent,
    ) {
        let mut internal = self.0.lock().unwrap();
        if let Some(serial) = internal.last_tablet_serial {
            internal.remember(seat, serial);
        }
        internal.motion(event.location);
    }

    fn axis(
        &self,
        _seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        _tool_descriptor: &TabletToolDescriptor,
        _frame: ToolAxisFrame,
    ) {
    }

    fn button(
        &self,
        seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        _tool_descriptor: &TabletToolDescriptor,
        event: &ToolButtonEvent,
    ) {
        let mut internal = self.0.lock().unwrap();
        let button = match event.button {
            0x14b => Button::Right,
            0x14c => Button::Middle,
            _ => return,
        };
        internal.remember(seat, event.serial);
        internal.button(button, event.state);
    }

    fn frame(
        &self,
        _seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        _tool_descriptor: &TabletToolDescriptor,
        _time: InputTime,
    ) {
    }
}

impl<P: Program + Send + 'static> PointerTarget<crate::state::State> for UiElement<P> {
    fn enter(
        &self,
        seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        event: &PointerMotionEvent,
    ) {
        let mut internal = self.0.lock().unwrap();
        internal.remember(seat, event.serial);
        internal.motion(event.location);
    }

    fn motion(
        &self,
        seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        event: &PointerMotionEvent,
    ) {
        let mut internal = self.0.lock().unwrap();
        internal.remember(seat, event.serial);
        internal.motion(event.location);
    }

    fn relative_motion(
        &self,
        _seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        _event: &RelativeMotionEvent,
    ) {
    }

    fn button(
        &self,
        seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        event: &PointerButtonEvent,
    ) {
        let mut internal = self.0.lock().unwrap();
        let button = match event.button {
            0x110 => Button::Left,
            0x111 => Button::Right,
            0x112 => Button::Middle,
            _ => return,
        };
        internal.remember(seat, event.serial);
        internal.button(button, event.state);
    }

    fn axis(
        &self,
        _seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        frame: PointerAxisFrame,
    ) {
        // Logical pixels, taking either wheel direction to scroll along the bar.
        let (x, y) = match frame.v120 {
            Some((x, y)) => (x as f64 / 120. * 60., y as f64 / 120. * 60.),
            None => frame.axis,
        };
        let amount = if x.abs() > y.abs() { x } else { y };
        let mut internal = self.0.lock().unwrap();
        let messages = internal.pointer.scroll(amount as f32);
        internal.dispatch(messages);
    }

    fn frame(&self, _seat: &Seat<crate::state::State>, _data: &mut crate::state::State) {}

    fn leave(
        &self,
        _seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        _serial: Serial,
        _time: InputTime,
    ) {
        self.0.lock().unwrap().leave();
    }

    fn gesture_swipe_begin(
        &self,
        _: &Seat<crate::state::State>,
        _: &mut crate::state::State,
        _: &GestureSwipeBeginEvent,
    ) {
    }
    fn gesture_swipe_update(
        &self,
        _: &Seat<crate::state::State>,
        _: &mut crate::state::State,
        _: &GestureSwipeUpdateEvent,
    ) {
    }
    fn gesture_swipe_end(
        &self,
        _: &Seat<crate::state::State>,
        _: &mut crate::state::State,
        _: &GestureSwipeEndEvent,
    ) {
    }
    fn gesture_pinch_begin(
        &self,
        _: &Seat<crate::state::State>,
        _: &mut crate::state::State,
        _: &GesturePinchBeginEvent,
    ) {
    }
    fn gesture_pinch_update(
        &self,
        _: &Seat<crate::state::State>,
        _: &mut crate::state::State,
        _: &GesturePinchUpdateEvent,
    ) {
    }
    fn gesture_pinch_end(
        &self,
        _: &Seat<crate::state::State>,
        _: &mut crate::state::State,
        _: &GesturePinchEndEvent,
    ) {
    }
    fn gesture_hold_begin(
        &self,
        _: &Seat<crate::state::State>,
        _: &mut crate::state::State,
        _: &GestureHoldBeginEvent,
    ) {
    }
    fn gesture_hold_end(
        &self,
        _: &Seat<crate::state::State>,
        _: &mut crate::state::State,
        _: &GestureHoldEndEvent,
    ) {
    }
}

impl<P: Program + Send + 'static> TouchTarget<crate::state::State> for UiElement<P> {
    fn down(
        &self,
        seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        event: &TouchDownEvent,
    ) {
        let mut internal = self.0.lock().unwrap();
        // One finger at a time.
        if internal.touch.is_some() {
            return;
        }
        internal.touch = Some(event.slot.into());
        internal.remember(seat, event.serial);
        internal.motion(event.location);
        internal.button(Button::Left, ButtonState::Pressed);
    }

    fn up(
        &self,
        _seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        event: &TouchUpEvent,
    ) {
        let mut internal = self.0.lock().unwrap();
        if internal.touch != Some(event.slot.into()) {
            return;
        }
        internal.touch = None;
        internal.button(Button::Left, ButtonState::Released);
        internal.leave();
    }

    fn motion(
        &self,
        _seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        event: &TouchMotionEvent,
    ) {
        let mut internal = self.0.lock().unwrap();
        if internal.touch == Some(event.slot.into()) {
            internal.motion(event.location);
        }
    }

    fn frame(
        &self,
        _seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        frame: FrameMarker,
    ) {
        self.0.lock().unwrap().last_touch_frame = Some(frame);
    }

    fn cancel(
        &self,
        _seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        frame: FrameMarker,
    ) {
        let mut internal = self.0.lock().unwrap();
        internal.last_touch_frame = Some(frame);
        internal.touch = None;
        internal.leave();
    }

    fn shape(
        &self,
        _seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        _event: &ShapeEvent,
    ) {
    }

    fn orientation(
        &self,
        _seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        _event: &OrientationEvent,
    ) {
    }

    fn last_frame(
        &self,
        _seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
    ) -> Option<FrameMarker> {
        self.0.lock().unwrap().last_touch_frame
    }
}

// Nothing the compositor draws takes keys.
impl<P: Program + Send + 'static> KeyboardTarget<crate::state::State> for UiElement<P> {
    fn enter(
        &self,
        _seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        _keys: Vec<KeysymHandle<'_>>,
        _serial: Serial,
    ) {
    }

    fn leave(
        &self,
        _seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        _serial: Serial,
    ) {
    }

    fn key(
        &self,
        _seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        _key: KeysymHandle<'_>,
        _state: KeyState,
        _serial: Serial,
        _time: InputTime,
    ) {
    }

    fn key_repeat(
        &self,
        _seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        _key: KeysymHandle<'_>,
        _serial: Serial,
        _time: InputTime,
    ) {
    }

    fn modifiers(
        &self,
        _seat: &Seat<crate::state::State>,
        _data: &mut crate::state::State,
        _modifiers: ModifiersState,
        _serial: Serial,
    ) {
    }
}

impl<P: Program + Send + 'static> IsAlive for UiElement<P> {
    fn alive(&self) -> bool {
        true
    }
}

impl<P: Program + Send + 'static> SpaceElement for UiElement<P> {
    fn bbox(&self) -> Rectangle<i32, Logical> {
        Rectangle::from_size(self.current_size())
    }

    fn is_in_input_region(&self, _point: &Point<f64, Logical>) -> bool {
        true
    }

    fn set_activate(&self, _activated: bool) {}

    fn output_enter(&self, output: &Output, _overlap: Rectangle<i32, Logical>) {
        self.0.lock().unwrap().outputs.insert(output.clone());
    }

    fn output_leave(&self, output: &Output) {
        self.0.lock().unwrap().outputs.remove(output);
    }

    fn z_index(&self) -> u8 {
        // meh, user-provided?
        RenderZindex::Shell as u8
    }

    #[profiling::function]
    fn refresh(&self) {
        let mut internal = self.0.lock().unwrap();
        let internal = &mut *internal;
        internal.buffers.retain(|scale, _| {
            internal.outputs.iter().any(|output| {
                output.current_scale().fractional_scale() * internal.additional_scale == **scale
            })
        });
    }
}

impl<P: Program + Send + 'static> UiElement<P> {
    pub fn push_render_elements<R>(
        &self,
        renderer: &mut R,
        location: Point<i32, Physical>,
        mut scale: Scale<f64>,
        alpha: f32,
        mut radii: [u8; 4],
        push_above: &mut dyn FnMut(UiRenderElement<R>),
        push_below: Option<&mut dyn FnMut(UiRenderElement<R>)>,
    ) where
        R: AsGlowRenderer + ImportMem,
        R::TextureId: Send + Clone + 'static,
    {
        let mut internal = self.0.lock().unwrap();
        // makes partial borrows easier
        let internal = &mut *internal;
        let additional_scale = internal.additional_scale;
        scale = scale * additional_scale;
        let logical = internal
            .size
            .to_f64()
            .upscale(additional_scale)
            .to_i32_round();

        let Some(buffer) = internal.frame(scale.x) else {
            return;
        };
        let size = buffer.size;
        let Some(pixels) = buffer.pixels.as_ref() else {
            return;
        };
        match MemoryRenderBufferRenderElement::from_buffer(
            renderer,
            location.to_f64(),
            pixels,
            Some(alpha),
            Some(Rectangle::from_size(
                size.to_f64()
                    .to_logical(1., Transform::Normal)
                    .to_i32_round(),
            )),
            Some(logical),
            Kind::Unspecified,
        ) {
            Ok(element) => push_above(element.into()),
            Err(err) => tracing::warn!("What? {:?}", err),
        }

        if internal.theme.transparent {
            for radius in radii.iter_mut() {
                *radius = ((*radius as f64) * additional_scale).round() as u8;
            }

            match BlurElement::from_state(
                renderer,
                &mut internal.blur,
                Rectangle::new(
                    location
                        .to_f64()
                        .to_logical(scale)
                        .upscale(additional_scale),
                    logical.to_f64(),
                ),
                scale.x,
                radii,
                (internal.theme.cosmic().frosted as u8 + 1) as usize,
            ) {
                Ok(Some(elem)) => {
                    if let Some(push_below) = push_below {
                        push_below(elem.into())
                    } else {
                        push_above(elem.into())
                    }
                }
                Ok(None) => {}
                Err(err) => tracing::warn!("Blur elem error: {:?}", err),
            }
        }
    }
}

render_elements! {
    pub UiRenderElement<R> where R: ImportMem + AsGlowRenderer, R::TextureId: Send;
    UI=MemoryRenderBufferRenderElement<R>,
    Blur=BlurElement,
}
