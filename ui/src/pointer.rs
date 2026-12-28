// SPDX-License-Identifier: GPL-3.0-only

//! Pointer input against the regions a drawn frame reports.
//!
//! The compositor already knows where the pointer is, so GPUI draws and this
//! decides what a press or a release means.

/// A rectangle in logical pixels from the surface's top left corner.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn contains(&self, (x, y): (f32, f32)) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
}

/// What a region sends.
#[derive(Clone, Debug)]
pub struct Handlers<M> {
    /// The left button went down on it.
    pub press: Option<M>,
    /// The left button went down and up on it.
    pub click: Option<M>,
    /// The left button was pressed twice in a row.
    pub double_click: Option<M>,
    pub right_press: Option<M>,
    pub middle_click: Option<M>,
    pub enter: Option<M>,
    pub leave: Option<M>,
    pub scroll: Option<fn(f32) -> M>,
}

impl<M> Default for Handlers<M> {
    fn default() -> Self {
        Self {
            press: None,
            click: None,
            double_click: None,
            right_press: None,
            middle_click: None,
            enter: None,
            leave: None,
            scroll: None,
        }
    }
}

/// A part of a frame that reacts to the pointer. `id` stays the same between
/// frames for the same thing.
#[derive(Clone, Debug)]
pub struct Region<M> {
    pub id: u32,
    pub bounds: Rect,
    pub handlers: Handlers<M>,
}

/// How long after a press a second one counts as a double click.
pub const DOUBLE_CLICK_MS: u64 = 400;

/// The pointer's state over one surface.
///
/// Every method returns the messages to act on. Compare [`Self::hovered`] and
/// [`Self::pressed`] before and after to know whether to draw again.
#[derive(Debug)]
pub struct Pointer<M> {
    regions: Vec<Region<M>>,
    position: Option<(f32, f32)>,
    hovered: Option<u32>,
    pressed: Option<(u32, Button)>,
    last_press: Option<(u32, u64)>,
}

impl<M> Default for Pointer<M> {
    fn default() -> Self {
        Self {
            regions: Vec::new(),
            position: None,
            hovered: None,
            pressed: None,
            last_press: None,
        }
    }
}

impl<M: Clone> Pointer<M> {
    /// Takes the regions of the frame now on screen.
    pub fn set_regions(&mut self, regions: Vec<Region<M>>) {
        self.regions = regions;
    }

    pub fn regions(&self) -> &[Region<M>] {
        &self.regions
    }

    pub fn hovered(&self) -> Option<u32> {
        self.hovered
    }

    pub fn pressed(&self) -> Option<u32> {
        self.pressed.map(|(id, _)| id)
    }

    fn region(&self, id: u32) -> Option<&Region<M>> {
        self.regions.iter().find(|region| region.id == id)
    }

    /// The topmost region under the pointer: later regions are drawn above earlier ones.
    fn under(&self) -> Option<&Region<M>> {
        let position = self.position?;
        self.regions
            .iter()
            .rev()
            .find(|region| region.bounds.contains(position))
    }

    pub fn motion(&mut self, position: (f32, f32)) -> Vec<M> {
        self.position = Some(position);
        self.update_hover()
    }

    pub fn leave(&mut self) -> Vec<M> {
        self.position = None;
        self.pressed = None;
        self.update_hover()
    }

    fn update_hover(&mut self) -> Vec<M> {
        let under = self.under().map(|region| region.id);
        if under == self.hovered {
            return Vec::new();
        }
        let left = self.hovered.and_then(|id| self.region(id));
        let entered = under.and_then(|id| self.region(id));
        let messages = left
            .and_then(|region| region.handlers.leave.clone())
            .into_iter()
            .chain(entered.and_then(|region| region.handlers.enter.clone()))
            .collect();
        self.hovered = under;
        messages
    }

    /// `time` is in milliseconds, from any fixed start.
    pub fn press(&mut self, button: Button, time: u64) -> Vec<M> {
        let Some(region) = self.under() else {
            self.last_press = None;
            return Vec::new();
        };
        let (id, handlers) = (region.id, region.handlers.clone());
        self.pressed = Some((id, button));
        match button {
            Button::Left => {
                let double = self.last_press.is_some_and(|(last, at)| {
                    last == id && time.saturating_sub(at) <= DOUBLE_CLICK_MS
                });
                // A third press starts over.
                self.last_press = (!double).then_some((id, time));
                match handlers.double_click {
                    Some(message) if double => vec![message],
                    _ => handlers.press.into_iter().collect(),
                }
            }
            Button::Right => handlers.right_press.into_iter().collect(),
            Button::Middle => Vec::new(),
        }
    }

    pub fn release(&mut self, button: Button) -> Vec<M> {
        let Some((id, pressed)) = self.pressed else {
            return Vec::new();
        };
        if pressed != button {
            return Vec::new();
        }
        self.pressed = None;
        let Some(region) = self.under().filter(|region| region.id == id) else {
            return Vec::new();
        };
        match button {
            Button::Left => region.handlers.click.clone(),
            Button::Middle => region.handlers.middle_click.clone(),
            Button::Right => None,
        }
        .into_iter()
        .collect()
    }

    /// Scrolls the topmost region under the pointer that scrolls.
    pub fn scroll(&mut self, amount: f32) -> Vec<M> {
        let Some(position) = self.position else {
            return Vec::new();
        };
        self.regions
            .iter()
            .rev()
            .filter(|region| region.bounds.contains(position))
            .find_map(|region| region.handlers.scroll)
            .map(|scroll| scroll(amount))
            .into_iter()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region(id: u32, x: f32, width: f32, handlers: Handlers<String>) -> Region<String> {
        Region {
            id,
            bounds: Rect {
                x,
                y: 0.0,
                width,
                height: 10.0,
            },
            handlers,
        }
    }

    /// A bar that drags, with a button on top of it.
    fn pointer() -> Pointer<String> {
        let mut pointer = Pointer::default();
        pointer.set_regions(vec![
            region(
                1,
                0.0,
                100.0,
                Handlers {
                    press: Some("drag".into()),
                    double_click: Some("maximize".into()),
                    right_press: Some("menu".into()),
                    ..Default::default()
                },
            ),
            region(
                2,
                80.0,
                20.0,
                Handlers {
                    click: Some("close".into()),
                    enter: Some("in".into()),
                    leave: Some("out".into()),
                    ..Default::default()
                },
            ),
        ]);
        pointer
    }

    #[test]
    fn a_click_needs_the_release_on_the_same_region() {
        let mut pointer = pointer();
        pointer.motion((90.0, 5.0));
        assert!(pointer.press(Button::Left, 0).is_empty());
        assert_eq!(pointer.release(Button::Left), ["close"]);

        pointer.press(Button::Left, 1000);
        pointer.motion((10.0, 5.0));
        assert!(pointer.release(Button::Left).is_empty());
        assert_eq!(pointer.pressed(), None);
    }

    #[test]
    fn the_region_on_top_takes_the_press() {
        let mut pointer = pointer();
        pointer.motion((90.0, 5.0));
        assert!(pointer.press(Button::Left, 0).is_empty());
        pointer.release(Button::Left);
        pointer.motion((10.0, 5.0));
        assert_eq!(pointer.press(Button::Left, 1000), ["drag"]);
        assert_eq!(pointer.press(Button::Right, 1001), ["menu"]);
    }

    #[test]
    fn two_quick_presses_are_a_double_click_and_slow_ones_are_not() {
        let mut pointer = pointer();
        pointer.motion((10.0, 5.0));
        assert_eq!(pointer.press(Button::Left, 0), ["drag"]);
        assert_eq!(pointer.press(Button::Left, 200), ["maximize"]);
        assert_eq!(pointer.press(Button::Left, 300), ["drag"]);
        assert_eq!(pointer.press(Button::Left, 900), ["drag"]);
    }

    #[test]
    fn entering_and_leaving_are_reported_once() {
        let mut pointer = pointer();
        assert_eq!(pointer.motion((90.0, 5.0)), ["in"]);
        assert!(pointer.motion((91.0, 5.0)).is_empty());
        assert_eq!(pointer.leave(), ["out"]);
        assert_eq!(pointer.hovered(), None);
    }
}
