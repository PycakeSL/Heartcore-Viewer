//! Windows moved and resized with the mouse: they stay where they are let go,
//! and are anchored there.

use super::{default_work_area, frame, set_work_area, windows};
use egui::{Id, Pos2, Rect, Vec2};

const A: &str = "gesture_a";
const B: &str = "gesture_b";
const MAP: &str = "gesture_map";

/// Two floaters and a bare window (as the mini-map is), driven by pointer
/// events.
struct Session {
    ctx: egui::Context,
    frame: usize,
    screen: Vec2,
    alt: bool,
}

impl Session {
    fn new() -> Self {
        Self {
            ctx: egui::Context::default(),
            frame: 0,
            screen: Vec2::new(1600.0, 900.0),
            alt: false,
        }
    }

    fn run(&mut self, mut events: Vec<egui::Event>) {
        self.frame += 1;
        let modifiers = egui::Modifiers {
            alt: self.alt,
            ..Default::default()
        };
        events.insert(0, egui::Event::ModifiersChanged(modifiers));
        let palette = crate::theme::Theme::default().palette();
        let screen = Rect::from_min_size(Pos2::ZERO, self.screen);
        let input = egui::RawInput {
            screen_rect: Some(screen),
            time: Some(self.frame as f64 / 60.0),
            events,
            ..Default::default()
        };
        let mut output = self.ctx.run_ui(input, |ui| {
            let ctx = ui.ctx();
            set_work_area(ctx, default_work_area(screen));
            frame(ctx);
            let floater = |id, pos| {
                crate::ui::widgets::Floater::new(id, "Window", pos, Vec2::new(300.0, 200.0))
                    .silent()
                    .show(ctx, &palette, &mut true, |ui| {
                        ui.label("content");
                    });
            };
            floater(A, Pos2::new(200.0, 200.0));
            floater(B, Pos2::new(800.0, 400.0));
            let default = Rect::from_min_size(Pos2::new(1200.0, 100.0), Vec2::splat(200.0));
            let map_frame = egui::Frame::new().inner_margin(egui::Margin::same(2));
            crate::ui::widgets::bare_window(
                ctx,
                &palette,
                MAP,
                "Map",
                map_frame,
                default,
                Vec2::splat(64.0),
                false,
                false,
                |ui| {
                    ui.allocate_exact_size(ui.available_size(), egui::Sense::click());
                },
            );
        });
        output.textures_delta.clear();
    }

    fn idle(&mut self, frames: usize) {
        for _ in 0..frames {
            self.run(Vec::new());
        }
    }

    fn rect(&self, id: &str) -> Rect {
        self.ctx.memory(|m| m.area_rect(Id::unique(id))).expect("the window was shown")
    }

    fn button(pos: Pos2, pressed: bool) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// Press at `from` and hold the pointer at `to`.
    fn press_and_hold(&mut self, from: Pos2, to: Pos2) {
        self.run(vec![egui::Event::PointerMoved(from), Self::button(from, true)]);
        self.run(vec![egui::Event::PointerMoved(from.lerp(to, 0.5))]);
        for _ in 0..3 {
            self.run(vec![egui::Event::PointerMoved(to)]);
        }
    }

    fn release(&mut self, at: Pos2) {
        self.run(vec![Self::button(at, false)]);
        self.idle(3);
    }

    /// The title bar of a floater, where it is dragged by (past its
    /// title: egui's own style lets the text of a label be selected).
    fn title(&self, id: &str) -> Pos2 {
        self.rect(id).min + Vec2::new(170.0, 16.0)
    }

    /// Drag window `id` by its title so that its top left corner would
    /// be at `to`, and hold it there.
    fn hold_at(&mut self, id: &str, to: Pos2) -> Pos2 {
        let from = self.title(id);
        let target = from + (to - self.rect(id).min);
        self.press_and_hold(from, target);
        target
    }

    fn drop_at(&mut self, id: &str, to: Pos2) {
        let at = self.hold_at(id, to);
        self.release(at);
    }
}

/// A window stays exactly where it is dropped, near another one too and
/// with Alt held, and the others keep their place.
#[test]
fn a_window_stays_where_it_is_dropped() {
    let mut s = Session::new();
    s.idle(3);
    let a = s.rect(A);
    for alt in [false, true] {
        s.alt = alt;
        for at in [Pos2::new(900.0, 520.0), Pos2::new(a.right() + 6.0, a.top() + 5.0), a.right_top()] {
            s.drop_at(B, at);
            assert_eq!(s.rect(B).min, at);
            assert_eq!(s.rect(A), a);
        }
    }
    // touching each other, they still move one by one
    let b = s.rect(B);
    s.drop_at(A, a.min + Vec2::new(70.0, 50.0));
    assert_eq!(s.rect(B), b);
}

#[test]
fn a_completed_move_replaces_the_anchor_and_keeps_its_offset_on_viewer_resize() {
    let mut s = Session::new();
    s.idle(3);
    let saved = windows(&s.ctx, |w| w.placed[&Id::unique(A).value()].anchor);
    let at = s.hold_at(A, Pos2::new(650.0, 80.0));
    assert_eq!(
        windows(&s.ctx, |w| w.placed[&Id::unique(A).value()].anchor),
        saved,
        "choose only on release"
    );
    s.release(at);
    let rect = s.rect(A);
    assert_eq!(rect.min, Pos2::new(650.0, 80.0), "invisible anchoring does not move the window");
    let anchor = windows(&s.ctx, |w| w.placed[&Id::unique(A).value()].anchor.expect("released"));
    assert_eq!(anchor.point, egui::Align2::CENTER_TOP);
    s.screen = Vec2::new(1920.0, 1080.0);
    s.idle(3);
    assert_eq!(s.rect(A), rect.translate(Vec2::new(160.0, 0.0)));
    assert_eq!(windows(&s.ctx, |w| w.placed[&Id::unique(A).value()].anchor), Some(anchor));
    // A later move can select a different side midpoint.
    s.drop_at(A, Pos2::new(810.0, 800.0));
    let rect = s.rect(A);
    let anchor = windows(&s.ctx, |w| w.placed[&Id::unique(A).value()].anchor.expect("released again"));
    assert_eq!(anchor.point, egui::Align2::CENTER_BOTTOM);
    s.screen = Vec2::new(2240.0, 1200.0);
    s.idle(3);
    assert_eq!(s.rect(A), rect.translate(Vec2::new(160.0, 120.0)));
}

/// The window without a title bar is dragged by its surface and resized
/// by its edges.
#[test]
fn the_bare_window_moves_and_resizes() {
    let mut s = Session::new();
    s.idle(3);
    let map = s.rect(MAP);
    assert_eq!(map, Rect::from_min_size(Pos2::new(1200.0, 100.0), Vec2::splat(200.0)));
    let a = s.rect(A);
    // dragged by its middle, dropped just under A
    let from = map.center();
    let under = Pos2::new(a.left() + 3.0, a.bottom() - 5.0);
    let to = from + (under - map.min);
    s.press_and_hold(from, to);
    s.release(to);
    let map = s.rect(MAP);
    assert_eq!(map, Rect::from_min_size(under, Vec2::splat(200.0)));
    // its right edge dragged near the line of A's right edge
    let grab = Pos2::new(map.right(), map.center().y);
    let near = Pos2::new(a.right() - 6.0, grab.y);
    s.press_and_hold(grab, near);
    s.release(near);
    let resized = s.rect(MAP);
    assert_eq!((resized.left(), resized.right()), (map.left(), near.x));
    assert_eq!((resized.top(), resized.bottom()), (map.top(), map.bottom()));
    // and it does not go under its least size
    let grab = Pos2::new(resized.right(), resized.center().y);
    let far = Pos2::new(resized.left() - 100.0, grab.y);
    s.press_and_hold(grab, far);
    s.release(far);
    assert_eq!(s.rect(MAP).left(), map.left());
    assert!(s.rect(MAP).width() >= 64.0 && s.rect(MAP).width() < 80.0, "{:?}", s.rect(MAP));
}
