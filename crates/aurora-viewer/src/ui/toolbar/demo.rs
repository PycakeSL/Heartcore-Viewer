//! `AURORA_DEMO_TOOLBAR=1|context|drag|remove` (offline demo): the default
//! buttons, unlocked, for this run only (docs/TESTING.md). `1` opens the
//! "Toolbar buttons" window at frame 300, `context` the right click of the
//! Inventory button at frame 400; `drag` holds that button over the end of
//! the bar from frame 400, and `remove` over the world.

use super::{ToolbarSettings, ToolbarUi};
use crate::ui::{bar_scale, bars};
use egui::{Event, PointerButton, Pos2};

fn mode() -> Option<&'static str> {
    static MODE: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    MODE.get_or_init(|| std::env::var("AURORA_DEMO_TOOLBAR").ok()).as_deref()
}

/// The buttons of the run, when it is one of these scenarios.
pub fn demo_settings() -> Option<ToolbarSettings> {
    mode().map(|_| ToolbarSettings::default())
}

/// The pointer's events of the scenario at `frame`, on the real widgets.
pub fn demo_events(ctx: &egui::Context, frame: u64, state: &mut ToolbarUi) -> Vec<Event> {
    let Some(mode) = mode() else { return Vec::new() };
    if mode == "1" && frame == 300 {
        state.open = true;
    }
    let place = |command: &str| {
        let button = ctx.read_response(bars::tool_button_id(command))?;
        Some(bar_scale::layer_rect_on_screen(ctx, button.layer_id, button.rect))
    };
    let Some(from) = place("inventory").filter(|_| frame >= 400) else {
        return Vec::new();
    };
    let press = |pos: Pos2, button: PointerButton, pressed: bool| Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Default::default(),
    };
    let at = from.center();
    match (mode, frame) {
        ("context", 400 | 401) => vec![Event::PointerMoved(at), press(at, PointerButton::Secondary, frame == 400)],
        ("drag" | "remove", 400) => vec![Event::PointerMoved(at), press(at, PointerButton::Primary, true)],
        ("drag", 401..) => {
            let end = place("preferences").map_or(at, |last| last.right_center());
            vec![Event::PointerMoved(end)]
        }
        ("remove", 401..) => vec![Event::PointerMoved(ctx.content_rect().center())],
        _ => Vec::new(),
    }
}
