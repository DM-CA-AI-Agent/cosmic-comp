use crate::{
    backend::render::element::AsGlowRenderer,
    fl,
    utils::ui::{Program, UiElement, UiRenderElement},
};

use calloop::LoopHandle;
use cosmic_comp_ui::views::Badge;
use smithay::{
    backend::renderer::ImportMem,
    desktop::space::SpaceElement,
    output::Output,
    utils::{Logical, Physical, Point, Rectangle, Scale, Size},
};

#[derive(Debug, Clone)]
pub struct SwapIndicator {
    location: Point<i32, Logical>,
    elem: UiElement<SwapIndicatorInternal>,
}

impl SwapIndicator {
    pub fn new(
        evlh: LoopHandle<'static, crate::state::State>,
        mut theme: crate::theme::Theme,
    ) -> SwapIndicator {
        theme.transparent = theme.cosmic().frosted_system_interface;
        SwapIndicator {
            location: Point::default(),
            elem: UiElement::new(SwapIndicatorInternal, Size::from((1, 1)), evlh, theme),
        }
    }

    pub fn resize(&mut self, size: Size<i32, Logical>) {
        let minimum = self.elem.minimum_size();
        let new_size = Size::<i32, Logical>::new(size.w.min(minimum.w), size.h.min(minimum.h));
        let location = Point::new(
            size.w.saturating_sub(new_size.w) / 2,
            size.h.saturating_sub(new_size.h) / 2,
        );
        self.elem.resize(new_size);
        self.location = location;
    }

    pub fn push_render_elements<R>(
        &self,
        renderer: &mut R,
        location: Point<i32, Physical>,
        scale: Scale<f64>,
        alpha: f32,
        push_above: &mut dyn FnMut(UiRenderElement<R>),
        push_below: Option<&mut dyn FnMut(UiRenderElement<R>)>,
    ) where
        R: AsGlowRenderer + ImportMem,
        R::TextureId: Send + Clone + 'static,
    {
        self.elem.push_render_elements(
            renderer,
            location + self.location.to_physical_precise_round(scale),
            scale,
            alpha,
            self.elem
                .with_theme(|theme| theme.cosmic().radius_s())
                .map(|x| x.round() as u8),
            push_above,
            push_below,
        );
    }

    pub fn output_enter(&self, output: &Output) {
        self.elem
            .output_enter(output, Rectangle::default() /*unused*/);
    }

    pub fn output_leave(&self, output: &Output) {
        self.elem.output_leave(output);
    }
}

pub struct SwapIndicatorInternal;

impl Program for SwapIndicatorInternal {
    type View = Badge;

    fn view(&self) -> Option<Badge> {
        Some(Badge {
            icon: "window-swap-symbolic",
            label: fl!("swap-windows").into(),
        })
    }
}
