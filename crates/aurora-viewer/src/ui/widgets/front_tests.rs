//! Which window comes to the front, and in how many passes.

use super::*;

/// Is the floater `id` shown in front of the floater `other`? A window not
/// shown is behind every other, whatever its layer.
fn floater_above(ctx: &egui::Context, id: &str, other: &str) -> bool {
    let (id, other) = (egui::Id::unique(id), egui::Id::unique(other));
    ctx.memory(|m| {
        let place = |want: egui::Id| m.layer_ids().filter(|l| m.areas().is_visible(l)).position(|l| l.id == want);
        place(id) > place(other)
    })
}

/// A window asked to the front after it drew, another one going up in the
/// same pass, which egui then keeps above, goes up when it draws next.
#[test]
fn a_window_asked_to_the_front_late_goes_up_when_drawn() {
    let mut frames = elide_tests::Frames::new();
    let p = crate::theme::Theme::default().palette();
    let ctx = frames.ctx.clone();
    let mut open = [true, true];
    let mut draw = |frames: &mut elide_tests::Frames, after: &dyn Fn(&egui::Context)| {
        frames.run(Vec::new(), |ui| {
            for (n, name) in ["test front a", "test front b"].into_iter().enumerate() {
                Floater::new(name, "Window", egui::pos2(20.0 + 40.0 * n as f32, 20.0), Vec2::new(300.0, 200.0))
                    .silent()
                    .show(ui.ctx(), &p, &mut open[n], |ui| {
                        ui.label("body");
                    });
            }
            after(ui.ctx());
        });
    };
    draw(&mut frames, &|_| {});
    draw(&mut frames, &|_| {});
    assert!(floater_above(&ctx, "test front b", "test front a"));
    draw(&mut frames, &|ctx| {
        bring_floater_front(ctx, "test front a");
        ctx.move_to_top(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("test front b")));
    });
    assert!(floater_above(&ctx, "test front b", "test front a"), "not in this pass");
    draw(&mut frames, &|_| {});
    assert!(floater_above(&ctx, "test front a", "test front b"));
}

fn one_frame_tap(pos: egui::Pos2) -> Vec<egui::Event> {
    let mut events = vec![egui::Event::PointerMoved(pos)];
    events.extend([true, false].map(|pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    }));
    events
}

/// A fast tap on a button in the front window raises both its source and
/// destination in one egui pass. The destination must win without waiting
/// for the next displayed frame, and a later click must still raise its source.
#[test]
fn one_frame_button_tap_raises_the_requested_floater() {
    let mut frames = elide_tests::Frames::new();
    let ctx = frames.ctx.clone();
    let p = crate::theme::Theme::default().palette();
    let source = "activation source";
    let destination = "activation destination";
    let mut source_open = true;
    let mut destination_open = true;
    let mut draw = |frames: &mut elide_tests::Frames, events, raise_source: bool| {
        let mut passes = 0;
        let mut clicked = false;
        let mut button_pos = egui::Pos2::ZERO;
        frames.run(events, |ui| {
            passes += 1;
            if raise_source && ui.ctx().current_pass_index() == 0 {
                bring_floater_front(ui.ctx(), source);
            }
            let pressed = Floater::new(source, "People", egui::pos2(240.0, 60.0), Vec2::new(300.0, 200.0))
                .silent()
                .show(ui.ctx(), &p, &mut source_open, |ui| {
                    let response = ui.button("Open profile");
                    button_pos = response.rect.center();
                    response.clicked()
                });
            if pressed == Some(true) {
                clicked = true;
                show_floater(ui.ctx(), destination, &mut destination_open);
            }
            Floater::new(destination, "Profile", egui::pos2(20.0, 20.0), Vec2::new(300.0, 200.0))
                .silent()
                .show(ui.ctx(), &p, &mut destination_open, |ui| {
                    ui.label("body");
                });
        });
        (button_pos, passes, clicked)
    };
    draw(&mut frames, Vec::new(), false);
    draw(&mut frames, Vec::new(), true);
    let (button, passes, _) = draw(&mut frames, Vec::new(), false);
    assert_eq!(passes, 1);
    assert!(floater_above(&ctx, source, destination));
    draw(&mut frames, vec![egui::Event::PointerMoved(button)], false);
    let (_, passes, clicked) = draw(&mut frames, one_frame_tap(button), false);
    assert!(clicked, "the button received a press and release in one frame");
    assert_eq!(passes, 2, "the competing pointer raise needs one correction");
    assert!(floater_above(&ctx, destination, source), "the requested profile wins");

    let rect = ctx.memory(|m| m.area_rect(egui::Id::unique(source))).expect("source rect");
    let exposed = egui::pos2(rect.right() - 40.0, rect.center().y);
    assert_eq!(ctx.layer_id_at(exposed).map(|layer| layer.id), Some(egui::Id::unique(source)));
    draw(&mut frames, vec![egui::Event::PointerMoved(exposed)], false);
    let (_, passes, _) = draw(&mut frames, one_frame_tap(exposed), false);
    assert_eq!(passes, 1, "a later click needs no correction");
    assert!(floater_above(&ctx, source, destination));
}

/// The bottom bar is an ordinary area, but a newly opened window is already
/// above it. A one-frame tap must not request a second layout.
#[test]
fn one_frame_toolbar_tap_opens_a_new_floater_in_one_pass() {
    let mut frames = elide_tests::Frames::new();
    let ctx = frames.ctx.clone();
    let p = crate::theme::Theme::default().palette();
    let toolbar = "activation toolbar";
    let destination = "activation preferences";
    let mut open = false;
    let mut draw = |frames: &mut elide_tests::Frames, events| {
        let mut passes = 0;
        let mut clicked = false;
        let mut button_pos = egui::Pos2::ZERO;
        frames.run(events, |ui| {
            passes += 1;
            let button = egui::Area::new(egui::Id::unique(toolbar))
                .order(egui::Order::Middle)
                .fixed_pos(egui::pos2(20.0, 800.0))
                .show(ui.ctx(), |ui| ui.button("Open Preferences"))
                .inner;
            button_pos = button.rect.center();
            if button.clicked() && !clicked {
                clicked = true;
                toggle_floater(ui.ctx(), destination, &mut open);
            }
            window_named(destination).show(ui.ctx(), &p, &mut open, |ui| {
                ui.label("body");
            });
        });
        (button_pos, passes, clicked)
    };
    draw(&mut frames, Vec::new());
    let (button, _, _) = draw(&mut frames, Vec::new());
    draw(&mut frames, vec![egui::Event::PointerMoved(button)]);
    assert_eq!(
        ctx.layer_id_at(button),
        Some(egui::LayerId::new(egui::Order::Middle, egui::Id::unique(toolbar)))
    );
    let (_, passes, clicked) = draw(&mut frames, one_frame_tap(button));
    assert!(clicked, "the toolbar button opened the floater");
    assert!(floater_above(&ctx, destination, toolbar));
    assert_eq!(passes, 1, "the newly opened floater is already above the toolbar");
}

/// Ordinary helper-driven opens and repeated raises must not double the
/// interface work on frames with no competing input.
#[test]
fn uncontested_floater_helpers_do_not_discard_the_interface_pass() {
    let mut frames = elide_tests::Frames::new();
    let ctx = frames.ctx.clone();
    let p = crate::theme::Theme::default().palette();
    let name = "uncontested activation";
    let mut open = true;
    let mut draw = |frames: &mut elide_tests::Frames, request: bool| {
        let mut passes = 0;
        frames.run(Vec::new(), |ui| {
            passes += 1;
            if request && ui.ctx().current_pass_index() == 0 {
                show_floater(ui.ctx(), name, &mut open);
            }
            window_named(name).show(ui.ctx(), &p, &mut open, |ui| {
                ui.label("body");
            });
        });
        passes
    };
    draw(&mut frames, false);
    draw(&mut frames, false);
    for _ in 0..5 {
        assert_eq!(draw(&mut frames, true), 1);
    }
    // A toolbar or action handler may queue an open after the interface
    // pass, when there is no competing raise in the next frame.
    open = false;
    toggle_floater(&ctx, name, &mut open);
    let mut passes = 0;
    frames.run(Vec::new(), |ui| {
        passes += 1;
        window_named(name).show(ui.ctx(), &p, &mut open, |ui| {
            ui.label("body");
        });
    });
    assert!(open);
    assert_eq!(passes, 1);
}

/// A request that never opens its window must not raise it unexpectedly
/// on a much later frame.
#[test]
fn an_unfulfilled_floater_open_request_expires() {
    let mut frames = elide_tests::Frames::new();
    let ctx = frames.ctx.clone();
    let name = "unfulfilled open";
    let window = egui::Id::unique(name);
    assert!(toggle_floater_closing(&ctx, name, false));
    for _ in 0..3 {
        frames.run(Vec::new(), |_| {});
    }
    let mut passes = 0;
    frames.run(Vec::new(), |ui| {
        passes += 1;
        apply_floater_front(ui.ctx(), egui::LayerId::new(egui::Order::Middle, window));
    });
    assert_eq!(passes, 1);
    assert!(!ctx.memory(|m| m.layer_ids().any(|layer| layer.id == window)));
    assert_eq!(ctx.data(|d| d.get_temp::<u64>(window.with(FRONT))), None);
    assert!(ctx.data(|d| d.get_temp::<FrontActivation>(front_activation_id())).is_none());
}

/// A modal or other foreground layer remains above an explicitly raised
/// ordinary floater. A newer activation replaces an older pending retry.
#[test]
fn floater_helpers_respect_newer_requests_and_foreground_order() {
    let mut frames = elide_tests::Frames::new();
    let ctx = frames.ctx.clone();
    let p = crate::theme::Theme::default().palette();
    let names = ["activation a", "activation b", "activation foreground"];
    let mut open = [true, true, true];
    let mut draw = |frames: &mut elide_tests::Frames, requests: &[usize]| {
        frames.run(Vec::new(), |ui| {
            if ui.ctx().current_pass_index() == 0 {
                for &n in requests {
                    expand_floater(ui.ctx(), names[n]);
                }
            }
            for (n, name) in names.into_iter().enumerate() {
                let mut floater = window_named(name);
                if n == 2 {
                    floater.order = egui::Order::Foreground;
                }
                floater.show(ui.ctx(), &p, &mut open[n], |ui| {
                    ui.label("body");
                });
            }
        });
    };
    draw(&mut frames, &[]);
    draw(&mut frames, &[]);
    draw(&mut frames, &[1, 0]);
    assert!(floater_above(&ctx, names[0], names[1]), "the latest request wins");
    assert!(floater_above(&ctx, names[2], names[0]), "foreground keeps precedence");
    draw(&mut frames, &[1]);
    assert!(floater_above(&ctx, names[1], names[0]));
    assert!(floater_above(&ctx, names[2], names[1]));
}

fn window_named(name: &str) -> Floater<'_> {
    Floater::new(name, "Window", egui::pos2(20.0, 20.0), Vec2::new(300.0, 200.0)).silent()
}
