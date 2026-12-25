//! The card of the account that logs in: it moves to the middle of the
//! screen with the connection's progress in it, while the others fade out.
use crate::theme::Palette;
use egui::epaint::ClippedShape;
use egui::{Context, Order, Rect, Vec2};

#[derive(Clone)]
pub struct Snapshot {
    pub rect: Rect,
    pub action: Rect,
    pub shapes: Vec<ClippedShape>,
}

pub struct Transition {
    selected: Snapshot,
    others: Vec<Snapshot>,
    started: f64,
    sent: bool,
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Transition {
    pub fn new(ctx: &Context, selected: Snapshot, others: Vec<Snapshot>) -> Self {
        Self {
            selected,
            others,
            started: ctx.input(|i| i.time),
            sent: false,
        }
    }

    /// Emit one connection request while the 0.62-second move animates.
    /// Keep the account visible with live progress until success or a challenge.
    pub fn draw(&mut self, ctx: &Context, p: &Palette, progress: Option<(&str, f32)>, form: &mut super::LoginForm) -> bool {
        let now = ctx.input(|i| i.time);
        let elapsed = (now - self.started).max(0.0) as f32;
        // Register the animation layer before the status area, so its snapshot
        // cannot cover the live progress (and normal modals remain above both).
        let painter = egui::Area::new(egui::Id::unique("login_transition"))
            .order(Order::Foreground)
            .interactable(false)
            .fade_in(false)
            .fixed_pos(ctx.content_rect().min)
            .show(ctx, |ui| {
                ui.set_min_size(ctx.content_rect().size());
                ui.painter().clone()
            })
            .inner;
        let fade = 1.0 - smooth(elapsed / 0.55);
        if fade > 0.0 {
            for card in &self.others {
                for source in &card.shapes {
                    let mut faded = painter.with_clip_rect(source.clip_rect.intersect(card.rect));
                    faded.multiply_opacity(fade);
                    faded.add(source.shape.clone());
                }
            }
        }
        let movement = smooth((elapsed - 0.08) / 0.54);
        let offset = (ctx.content_rect().center() - self.selected.rect.center()) * movement;
        let scale = 1.0 + 0.025 * movement;
        paint_snapshot(&painter, &self.selected, offset, scale);
        let transform = egui::emath::TSTransform::new(offset + self.selected.rect.center().to_vec2() * (1.0 - scale), scale);
        let card = transform.mul_rect(self.selected.rect);
        let style = ctx.global_style();
        let pulse = 0.5 + 0.2 * (now as f32 * 5.0).sin();
        painter.rect_stroke(
            card,
            style.visuals.window_corner_radius,
            egui::Stroke::new(1.5, p.teal.gamma_multiply(pulse)),
            egui::StrokeKind::Inside,
        );
        let action = transform.mul_rect(self.selected.action);
        if action.is_positive() {
            painter.rect_filled(action, style.visuals.widgets.inactive.corner_radius, p.field);
            egui::Area::new(egui::Id::unique("account_connection_progress"))
                .order(Order::Foreground)
                .fade_in(false)
                .fixed_pos(action.min + Vec2::new(6.0, 3.0))
                .show(ctx, |ui| {
                    ui.set_width(action.width() - 12.0);
                    super::credentials_form::connection_progress(ui, p, progress, form);
                });
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
        let connect = elapsed >= 0.1 && !self.sent && !ctx.will_discard();
        self.sent |= connect;
        connect
    }
}

fn paint_snapshot(painter: &egui::Painter, snapshot: &Snapshot, offset: Vec2, scale: f32) {
    let transform = egui::emath::TSTransform::new(offset + snapshot.rect.center().to_vec2() * (1.0 - scale), scale);
    for source in &snapshot.shapes {
        let mut shape = source.shape.clone();
        shape.transform(transform);
        painter
            .with_clip_rect(transform.mul_rect(source.clip_rect.intersect(snapshot.rect)))
            .add(shape);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, Shape};

    #[test]
    fn validation_requests_once_and_keeps_progress_in_the_card() {
        let ctx = Context::default();
        let p = crate::theme::Theme::default().palette();
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
        let rect = Rect::from_min_size(Pos2::new(160.0, 100.0), Vec2::new(264.0, 400.0));
        let action = Rect::from_min_size(Pos2::new(176.0, 448.0), Vec2::new(232.0, 36.0));
        let mut transition = Transition {
            selected: Snapshot {
                rect,
                action,
                shapes: vec![ClippedShape::new(screen, Shape::rect_filled(rect, 2.0, p.panel))],
            },
            others: Vec::new(),
            started: 0.0,
            sent: false,
        };
        let mut requests = 0;
        let mut output = None;
        let mut form = super::super::LoginForm::default();
        for time in [0.05, 0.12, 0.3, 0.7, 1.2, 5.0] {
            output = Some(super::super::test_output(ctx.run_ui(
                egui::RawInput {
                    time: Some(time),
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ui| {
                    if transition.draw(
                        ui.ctx(),
                        &p,
                        Some((aurora_i18n::tr!("session-connecting-to-login-server"), 0.35)),
                        &mut form,
                    ) {
                        requests += 1;
                    }
                },
            )));
            if time == 0.05 {
                assert_eq!(requests, 0);
            } else {
                assert_eq!(requests, 1);
            }
        }
        let output = output.expect("synthetic frame");
        let centered = Rect::from_center_size(screen.center(), rect.size() * 1.025);
        let progress_text = output
            .shapes
            .iter()
            .find_map(|source| match &source.shape {
                Shape::Text(text) if text.galley.text() == aurora_i18n::tr!("session-connecting-to-login-server") => {
                    Some(Rect::from_min_size(text.pos, text.galley.size()))
                }
                _ => None,
            })
            .expect("in-card server progress");
        assert!(centered.contains_rect(progress_text));
        let text_index = output.shapes.iter().position(|source| matches!(&source.shape, Shape::Text(text) if text.galley.text() == aurora_i18n::tr!("session-connecting-to-login-server"))).expect("status text");
        let cover_index = output
            .shapes
            .iter()
            .position(|source| matches!(&source.shape, Shape::Rect(rect) if rect.fill == p.field))
            .expect("status background");
        assert!(text_index > cover_index, "the status must paint above the account snapshot");
        assert!(
            !output
                .shapes
                .iter()
                .any(|source| matches!(&source.shape, Shape::Rect(rect) if rect.rect == screen && rect.fill.a() == 255))
        );
    }
}
