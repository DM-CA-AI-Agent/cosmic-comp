use cosmic_comp::hooks::{Decorations, Hooks};
use cosmic_comp::shell::element::stack::{
    CosmicStackInternal, DefaultDecorations as DefaultStackDecorations,
};
use cosmic_comp::shell::element::window::{
    CosmicWindowInternal, DefaultDecorations as DefaultWindowDecorations,
};
use cosmic_comp_ui::views::{Header, StackBar};
use std::sync::Arc;

/// The struct implementing the Decorations hook: it marks every title.
#[derive(Debug)]
struct AddIndicator<Lower> {
    lower: Lower,
}

impl<Lower: Decorations<CosmicWindowInternal, Header>> Decorations<CosmicWindowInternal, Header>
    for AddIndicator<Lower>
{
    fn view(&self, window: &CosmicWindowInternal) -> Header {
        let mut header = self.lower.view(window);
        header.title = format!("● {}", header.title).into();
        header
    }
}

impl<Lower: Decorations<CosmicStackInternal, StackBar>> Decorations<CosmicStackInternal, StackBar>
    for AddIndicator<Lower>
{
    fn view(&self, stack: &CosmicStackInternal) -> StackBar {
        let mut bar = self.lower.view(stack);
        for tab in &mut bar.tabs {
            tab.title = format!("● {}", tab.title).into();
        }
        bar
    }
}

/// The customized cosmic-comp entrypoint
fn main() -> Result<(), Box<dyn std::error::Error>> {
    cosmic_comp::run(Hooks {
        window_decorations: Some(Arc::new(AddIndicator {
            lower: DefaultWindowDecorations,
        })),
        stack_decorations: Some(Arc::new(AddIndicator {
            lower: DefaultStackDecorations,
        })),
    })
}
