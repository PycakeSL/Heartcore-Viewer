// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llfloaterland.cpp, newview/llfloaterland.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! About Land as Aurora draws it, the second design of 2026-12-12: the window's own glass with the parcel's picture blurred
//! over its top quarter, a header (the region line, the parcel's name, what
//! the agent is to it, the pages) over three pages,
//! "Overview" for everyone (`overview.rs`), "Manage" for the settings and
//! "People and objects" for the lists (`manage.rs`, `people.rs`). Nothing
//! of Firestorm's floater is left out and the protocol is the same.

use super::manage::Section;
use super::{LandUi, View, manage, overview, people};
use crate::theme::Palette;
use crate::ui::widgets;
use crate::world::World;
use aurora_net::ParcelInfo;
use egui::epaint::{Mesh, Vertex, WHITE_UV};
use egui::{Color32, Pos2, Rect, Sense, Shape, Vec2, pos2, vec2};
use std::collections::HashMap;
use uuid::Uuid;

/// The pieces the pages share with the other redesigned windows.
pub(super) use crate::ui::sheet::{cover_uv, semibold};

/// The three pages of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Page {
    #[default]
    Overview,
    Manage,
    People,
}

impl Page {
    pub(super) const ALL: [Page; 3] = [Page::Overview, Page::Manage, Page::People];

    /// Name of the page for AURORA_DEMO_LAND, whatever the language.
    pub(super) fn key(self) -> &'static str {
        match self {
            Page::Overview => "overview",
            Page::Manage => "manage",
            Page::People => "people",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Page::Overview => aurora_i18n::tr!("ui-land-overview-tab"),
            Page::Manage => aurora_i18n::tr!("ui-land-overview-manage-tab"),
            Page::People => aurora_i18n::tr!("ui-land-people-tab"),
        }
    }

    /// Where one of the Legacy Viewer's tabs went (AURORA_DEMO_LAND names
    /// them): its page, and on "Manage" its section (the covenant is a card
    /// of the overview).
    pub(super) fn of(tab: &str) -> Option<(Page, Option<Section>)> {
        let section = match tab {
            "covenant" => return Some((Page::Overview, None)),
            "general" => Section::General,
            "objects" => Section::Objects,
            "options" => Section::Options,
            "media" | "sound" => Section::Media,
            "access" => Section::Access,
            "experiences" => Section::Experiences,
            "environment" => Section::Environment,
            _ => return None,
        };
        Some((Page::Manage, Some(section)))
    }
}

/// Default size: the mockup's wide window, the size of Region / Estate.
pub(super) const SIZE: Vec2 = Vec2::new(1000.0, 720.0);
/// The compact window of the mockup (its boards are 450 wide; the window
/// takes 500 so that every row of Manage still fits on one line).
pub(super) const MIN_SIZE: Vec2 = Vec2::new(500.0, 600.0);

/// The two layouts of the mockup: wide, and compact under `WIDE_FROM`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Size {
    Wide,
    Compact,
}

/// The narrowest window the wide layout takes: the square picture's 360 px
/// column, the cards beside it, the margins.
const WIDE_FROM: f32 = 800.0;

impl Size {
    /// The layout for a window `width` wide.
    pub(super) fn of(width: f32) -> Size {
        if width >= WIDE_FROM { Size::Wide } else { Size::Compact }
    }
}

/// Whether the agent may change something on the parcel
/// (isParcelModifiableByAgent with any power, as the lock banner of
/// "Manage" says it).
fn manages(v: &View) -> bool {
    v.parcel.is_some() && manage::lock_banner(v, "").is_none()
}

/// The pages of the window: People only for who may manage something there,
/// never for a visitor (the user's choice: not even greyed out).
fn pages_for(v: &View) -> Vec<Page> {
    Page::ALL.into_iter().filter(|pg| *pg != Page::People || manages(v)).collect()
}

/// What the window draws with, besides the parcel.
pub(super) struct Pictures<'a> {
    /// Textures by asset (the parcel snapshot).
    pub images: &'a HashMap<Uuid, egui::TextureHandle>,
    /// Profile pictures by resident.
    pub avatars: &'a HashMap<Uuid, egui::TextureHandle>,
}

/// How far the band runs under the header, fading out (the mockup's
/// round 22: the title bar and the header, then the fade).
const BAND_BELOW: f32 = 36.0;
/// Its rows: the fade is drawn in this many steps.
const BAND_ROWS: usize = 16;

/// The band's opacity `t` of the way down: 60 % at the top, then
/// 0.6 (1 − t)², nothing at the bottom (the mockup's round 20).
pub(super) fn band_alpha(t: f32) -> f32 {
    0.6 * (1.0 - t.clamp(0.0, 1.0)).powi(2)
}

/// The shade behind the name `x` of the way across the band: 55 % at the
/// left edge, 30 % at 40 %, nothing from 75 %.
pub(super) fn shade_alpha(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    if x < 0.4 {
        0.55 - 0.25 * x / 0.4
    } else if x < 0.75 {
        0.3 * (0.75 - x) / 0.35
    } else {
        0.0
    }
}

/// Width of the band's blurred picture: enough for a smooth blur across
/// the window, small enough to make at once when the picture arrives.
const BAND_SIDE: usize = 96;

/// The parcel's picture made into the band: shrunk to `BAND_SIDE` pixels
/// across (an average of the pixels each one covers), blurred by three
/// box passes (close to a Gaussian of 2.5 px, the mockup's blur at the
/// window's width) and saturated by 1.2 as the mockup's filter.
pub(crate) fn band_image(w: usize, h: usize, rgba: &[u8]) -> egui::ColorImage {
    let (w, h) = (w.max(1), h.max(1));
    let bw = BAND_SIDE;
    let bh = ((BAND_SIDE * h) as f32 / w as f32).round().clamp(1.0, BAND_SIDE as f32 * 2.0) as usize;
    let mut px = vec![[0.0_f32; 3]; bw * bh];
    for by in 0..bh {
        for bx in 0..bw {
            let (x0, x1) = (bx * w / bw, ((bx + 1) * w / bw).max(bx * w / bw + 1).min(w));
            let (y0, y1) = (by * h / bh, ((by + 1) * h / bh).max(by * h / bh + 1).min(h));
            let mut sum = [0.0_f32; 3];
            let mut n = 0.0_f32;
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = (y * w + x) * 4;
                    // weighed by its alpha: a see-through part is dark,
                    // as the picture shows on the window's dark card
                    if let Some(c) = rgba.get(i..i + 4) {
                        let a = f32::from(c[3]) / 255.0;
                        for k in 0..3 {
                            sum[k] += f32::from(c[k]) * a;
                        }
                        n += 1.0;
                    }
                }
            }
            px[by * bw + bx] = sum.map(|v| v / n.max(1.0));
        }
    }
    for _ in 0..3 {
        px = box_pass(&px, bw, bh, 2, true);
        px = box_pass(&px, bw, bh, 2, false);
    }
    let mut out = Vec::with_capacity(bw * bh * 4);
    for c in px {
        let luma = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
        for v in c {
            out.push((luma + (v - luma) * 1.2).round().clamp(0.0, 255.0) as u8);
        }
        out.push(255);
    }
    egui::ColorImage::from_rgba_unmultiplied([bw, bh], &out)
}

/// One box blur of `radius` along the rows (`across`) or the columns, the
/// edges repeated.
fn box_pass(px: &[[f32; 3]], w: usize, h: usize, radius: i64, across: bool) -> Vec<[f32; 3]> {
    let mut out = vec![[0.0_f32; 3]; px.len()];
    let n = (2 * radius + 1) as f32;
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0.0_f32; 3];
            for d in -radius..=radius {
                let (sx, sy) = if across {
                    ((x as i64 + d).clamp(0, w as i64 - 1) as usize, y)
                } else {
                    (x, (y as i64 + d).clamp(0, h as i64 - 1) as usize)
                };
                let c = px[sy * w + sx];
                for k in 0..3 {
                    sum[k] += c[k];
                }
            }
            out[y * w + x] = sum.map(|v| v / n);
        }
    }
    out
}

/// The band's two meshes over `rect` (the window's rect): the blurred
/// picture (`tex`, cut to cover the band) and the shade over its left, both
/// fading downwards. They stay inside the window's 1 px border, so its
/// smooth edge still shows, follow the round of its top corners (`radius`)
/// row by row, and end in a 1 px fringe that fades to nothing: meshes have
/// no anti-aliasing of their own, the fringe is theirs.
fn band_meshes(p: &Palette, rect: Rect, tex: egui::TextureId, tex_size: [usize; 2], radius: f32) -> [Mesh; 2] {
    let full = rect;
    let rect = Rect::from_min_max(rect.min + vec2(BORDER, BORDER), pos2(rect.right() - BORDER, rect.bottom()));
    let r = (radius - BORDER).max(0.0);
    let uv = cover_uv(tex_size[0], tex_size[1], full.size());
    let uv_at = |pos: Pos2| {
        let f = (pos - full.min) / full.size();
        pos2(uv.min.x + f.x * uv.width(), uv.min.y + f.y * uv.height())
    };
    // the rows: the fringe above, the round of the corners, then the fade
    let mut rows: Vec<(f32, bool)> = vec![(rect.top() - 1.0, true)];
    if r > 0.0 {
        rows.extend((0..CORNER_ROWS).map(|k| (rect.top() + r * k as f32 / CORNER_ROWS as f32, false)));
    }
    rows.extend(
        (0..=BAND_ROWS)
            .map(|i| rect.top() + i as f32 / BAND_ROWS as f32 * rect.height())
            .filter(|y| *y >= rect.top() + r)
            .map(|y| (y, false)),
    );
    // how far in the corner's round is at `y`
    let inset = |y: f32| {
        let dy = rect.top() + r - y;
        if dy <= 0.0 { 0.0 } else { r - (r * r - dy * dy).max(0.0).sqrt() }
    };
    let mut picture = Mesh::with_texture(tex);
    let mut shade = Mesh::default();
    for (y, fringe_row) in &rows {
        let t = ((y - rect.top()) / rect.height()).clamp(0.0, 1.0);
        let a = if *fringe_row { 0.0 } else { band_alpha(t) };
        let (l, rr) = (rect.left() + inset(*y), rect.right() - inset(*y));
        let mid = |f: f32| (rect.left() + f * rect.width()).clamp(l, rr);
        let cols = [
            (l - 1.0, true),
            (l, false),
            (mid(0.4), false),
            (mid(0.75), false),
            (rr, false),
            (rr + 1.0, true),
        ];
        for (x, fringe_col) in cols {
            let alpha = if fringe_col { 0.0 } else { a };
            let pos = pos2(x, *y);
            let f = ((x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            picture.vertices.push(Vertex {
                pos,
                uv: uv_at(pos),
                color: widgets::PICTURE_TINT.gamma_multiply(alpha),
            });
            shade.vertices.push(Vertex {
                pos,
                uv: WHITE_UV,
                color: p.navy.gamma_multiply(alpha / 0.6 * shade_alpha(f)),
            });
        }
    }
    let n = 6u32;
    for i in 0..rows.len() as u32 - 1 {
        for j in 0..n - 1 {
            let (a, b) = (i * n + j, i * n + j + 1);
            let (c, d) = (a + n, b + n);
            for m in [&mut picture, &mut shade] {
                m.add_triangle(a, b, d);
                m.add_triangle(a, d, c);
            }
        }
    }
    [picture, shade]
}

/// The window's border the band leaves showing.
const BORDER: f32 = 1.0;
/// The rows that draw the round of a top corner.
const CORNER_ROWS: usize = 6;

/// The parcel's picture blurred behind the title bar and the header, down to
/// `BAND_BELOW` under `head_bottom` (`Floater::backdrop`), once
/// `App::land_band` has made it.
fn band(ui: &egui::Ui, p: &Palette, s: &mut LandUi, parcel: &ParcelInfo, head_bottom: f32) {
    if parcel.snapshot_id.is_nil() {
        return;
    }
    s.wanted_images.insert(parcel.snapshot_id);
    s.band_source = Some(parcel.snapshot_id);
    let Some((slot, window)) = widgets::floater_backdrop(ui) else {
        return;
    };
    let Some((_, tex)) = s.band.as_ref().filter(|(id, _)| *id == parcel.snapshot_id) else {
        return;
    };
    let bottom = (head_bottom + BAND_BELOW).clamp(window.top() + 1.0, window.bottom());
    let rect = Rect::from_min_max(window.min, pos2(window.right(), bottom));
    let radius = f32::from(ui.visuals().window_corner_radius.nw);
    let [picture, shade] = band_meshes(p, rect, tex.id(), tex.size(), radius);
    let painter = ui.ctx().layer_painter(ui.layer_id()).with_clip_rect(window);
    painter.set(slot, Shape::Vec(vec![Shape::mesh(picture), Shape::mesh(shade)]));
}

/// The switch of the pages: a glass groove, a lit face that slides to the
/// choice, the names. The choice clicked, if any.
fn switch(ui: &mut egui::Ui, p: &Palette, rect: Rect, id: egui::Id, choices: &[&str], lit: usize) -> Option<usize> {
    let radius = ui.visuals().widgets.inactive.corner_radius;
    ui.painter().rect_filled(rect, radius, p.field.gamma_multiply(0.6));
    let n = choices.len().max(1) as f32;
    let inner = rect.shrink(2.0);
    let cell_w = inner.width() / n;
    let at = ui.ctx().animate_value_with_time(id, lit as f32, 0.24);
    let knob = Rect::from_min_size(pos2(inner.left() + at * cell_w, inner.top()), vec2(cell_w, inner.height()));
    ui.painter().rect_filled(knob, radius, p.ink.gamma_multiply(0.16));
    let mut clicked = None;
    for (i, label) in choices.iter().enumerate() {
        let cell = Rect::from_min_size(pos2(inner.left() + i as f32 * cell_w, inner.top()), vec2(cell_w, inner.height()));
        let resp = ui.interact(cell, id.with(i), Sense::click());
        let on = i == lit;
        let ink = if on || resp.hovered() {
            p.ink
        } else {
            p.ink.lerp_to_gamma(p.muted, 0.45)
        };
        let job = if on {
            semibold(ui, label, 12.5, ink)
        } else {
            egui::text::LayoutJob::simple_singleline((*label).to_owned(), egui::FontId::proportional(12.5), ink)
        };
        let galley = ui.painter().layout_job(job);
        let left = cell.center().x - galley.size().x / 2.0;
        let pos = widgets::row_text_origin(ui.painter(), &galley, left, cell.center().y);
        ui.painter().galley(pos, galley, ink);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, *label));
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// The width a switch needs for its `choices`, each as wide as the widest,
/// with `pad` at each side.
fn switch_width(ui: &egui::Ui, choices: &[&str], pad: f32) -> f32 {
    let widest = choices
        .iter()
        .map(|label| ui.painter().layout_job(semibold(ui, label, 12.5, Color32::PLACEHOLDER)).size().x + pad * 2.0)
        .fold(0.0, f32::max);
    widest * choices.len() as f32 + 4.0
}

/// A line of text over the band, drawn once and crisp, on a soft dark
/// halo that keeps it readable on any picture: the mockup's text shadow
/// without copies of the glyphs (copies thicken and blur small text).
fn shadowed(ui: &egui::Ui, p: &Palette, galley: std::sync::Arc<egui::Galley>, pos: Pos2, ink: Color32) {
    let ink_rect = galley.mesh_bounds.translate(pos.to_vec2());
    let size = galley.size().y;
    scrim(ui, p, ink_rect, size);
    ui.painter().galley(pos, galley, ink);
}

/// The halo under text of `size` px covering `rect`: dark at its middle,
/// fading to nothing over about its height around it, with an eased edge
/// (two rings) so that no border shows.
fn scrim(ui: &egui::Ui, p: &Palette, rect: Rect, size: f32) {
    if !rect.is_finite() || rect.width() <= 0.0 {
        return;
    }
    let reach = (size * 1.2).clamp(10.0, 36.0);
    // eased: the alpha falls as (1 - s)² over five rings, so the halo has
    // no edge to see
    let rings: Vec<(Rect, f32)> = (0..=5)
        .map(|i| {
            let s = i as f32 / 5.0;
            (
                rect.expand2(vec2(reach * s.max(0.08), reach * s * 0.8)),
                SCRIM_ALPHA * (1.0 - s).powi(2),
            )
        })
        .collect();
    ui.painter().add(Shape::mesh(scrim_mesh(p.navy, &rings)));
}

/// How dark the halo is at its middle.
const SCRIM_ALPHA: f32 = 0.3;

/// Nested rectangles, each with its alpha, as one mesh: a filled core and a
/// band between each ring and the next, the alpha blending across it.
pub(super) fn scrim_mesh(color: Color32, rings: &[(Rect, f32)]) -> Mesh {
    let mut mesh = Mesh::default();
    let corners = |r: Rect| [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    for (rect, a) in rings {
        for c in corners(*rect) {
            mesh.vertices.push(Vertex {
                pos: c,
                uv: WHITE_UV,
                color: color.gamma_multiply(*a),
            });
        }
    }
    if rings.is_empty() {
        return mesh;
    }
    // the core
    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    // each band: four quads from ring i to ring i + 1
    for ring in 0..rings.len() as u32 - 1 {
        let i = ring * 4;
        let o = i + 4;
        for side in 0..4u32 {
            let (a, b) = (i + side, i + (side + 1) % 4);
            let (c, d) = (o + (side + 1) % 4, o + side);
            mesh.indices.extend_from_slice(&[a, b, c, a, c, d]);
        }
    }
    mesh
}

/// The room added at each side of the window's body, inside its margin.
const SIDE: f32 = 6.0;

/// The name's row: the name's line, 2 px, the region line.
const HEAD_ROW: f32 = NAME_SIZE * 1.25 + 2.0 + LINE_H;
/// The parcel's name: the one large text of the window, like the figures
/// of AO and Inspect.
const NAME_SIZE: f32 = 22.0;
/// The region line under the name.
const LINE_H: f32 = 16.0;
/// The page switch and the "…" button.
const TABS_H: f32 = 30.0;

/// The header's height: the name's row beside the pages; in the compact
/// layout the pages across the window under it.
fn head_height(size: Size) -> f32 {
    match size {
        Size::Wide => HEAD_ROW,
        Size::Compact => HEAD_ROW + 8.0 + TABS_H,
    }
}

/// What the header was asked: a page, and an action of its "…" menu.
#[derive(Default)]
struct HeadChoice {
    page: Option<Page>,
    more: overview::More,
}

/// The header under the title bar: the parcel's name and under it the
/// region line (region, place, rating); at the right the pages and "…" for
/// the rarer actions. The compact layout puts the pages across under the
/// name.
#[allow(clippy::too_many_arguments)]
fn header(
    ui: &mut egui::Ui,
    p: &Palette,
    s: &mut LandUi,
    v: &View,
    world: &mut World,
    parcel: &ParcelInfo,
    size: Size,
    pages: &[Page],
) -> HeadChoice {
    // renamed in place by who may (GP_LAND_CHANGE_IDENTITY), as the
    // Visibility section's name field
    let editable = v.can(crate::world::land::powers::LAND_CHANGE_IDENTITY);
    let full = ui.available_rect_before_wrap();
    let head = Rect::from_min_size(full.min, vec2(full.width(), head_height(size)));
    ui.allocate_rect(head, Sense::hover());
    let mut out = HeadChoice::default();

    // the name's row; the pages beside it in the wide layout
    let row = Rect::from_min_size(head.min, vec2(head.width(), HEAD_ROW));
    let top = match size {
        Size::Wide => head.top() + (HEAD_ROW - TABS_H) / 2.0,
        Size::Compact => row.center().y - TABS_H / 2.0,
    };
    let dots = Rect::from_min_size(pos2(row.right() - TABS_H, top), Vec2::splat(TABS_H));
    more_button(ui, p, v, parcel, dots, &mut out);

    let page_choices: Vec<&str> = pages.iter().map(|pg| pg.label()).collect();
    let lit_page = pages.iter().position(|pg| *pg == s.page).unwrap_or(0);
    let (tabs, name_right) = match size {
        Size::Wide => {
            let w = switch_width(ui, &page_choices, 10.0);
            let r = Rect::from_min_size(pos2(dots.left() - 10.0 - w, top), vec2(w, TABS_H));
            (r, r.left() - 20.0)
        }
        Size::Compact => (
            Rect::from_min_size(pos2(head.left(), row.bottom() + 8.0), vec2(head.width(), TABS_H)),
            dots.left() - 12.0,
        ),
    };
    if let Some(i) = switch(ui, p, tabs, ui.scope_id().with("land-pages"), &page_choices, lit_page) {
        out.page = Some(pages[i]);
    }

    let name_h = NAME_SIZE * 1.25;
    let name_rect = Rect::from_min_max(row.min, pos2(name_right.max(row.left() + 40.0), row.top() + name_h));
    name(ui, p, s, world, parcel, name_rect, NAME_SIZE, editable);
    let line = Rect::from_min_max(pos2(row.left(), name_rect.bottom() + 2.0), pos2(name_rect.right(), row.bottom()));
    region_line(ui, p, v, world, parcel, line, p.ink.lerp_to_gamma(p.muted, 0.35));
    out
}

/// The "…" button of the header: the rarer actions of Firestorm's floater.
fn more_button(ui: &mut egui::Ui, p: &Palette, v: &View, parcel: &ParcelInfo, rect: Rect, out: &mut HeadChoice) {
    let Some(t) = crate::ui::icons::global("dots-filled") else {
        return;
    };
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    let img = egui::Image::from_texture(egui::load::SizedTexture::new(t.id(), Vec2::splat(14.0))).tint(p.ink);
    let button = egui::Button::image(img).min_size(rect.size());
    crate::ui::menu::button(&mut child, p, button, |ui| {
        overview::more_items(ui, p, v, parcel, &mut out.more);
    })
    .on_hover_text(aurora_i18n::tr!("ui-land-overview-more"));
}

/// The parcel's name in large over the band: a field without a frame for
/// who may rename it (committed as the Visibility section's field is, on
/// Enter or when the focus leaves), else a label whose whole text shows on
/// hover and that a right click copies, as Firestorm's read-only name
/// field selects and copies (#5416).
#[allow(clippy::too_many_arguments)]
fn name(ui: &mut egui::Ui, p: &Palette, s: &mut LandUi, world: &mut World, parcel: &ParcelInfo, rect: Rect, size: f32, editable: bool) {
    let family = crate::ui::fonts::semibold(ui.ctx());
    if editable {
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        let font = egui::FontId::new(size, family);
        // the halo of the read-only name, under the field's text
        let text_w = ui
            .painter()
            .layout_no_wrap(s.name.text.clone(), font.clone(), p.ink)
            .size()
            .x
            .min(rect.width());
        if text_w > 0.0 {
            let ink = Rect::from_center_size(pos2(rect.left() + text_w / 2.0, rect.center().y), vec2(text_w, size * 0.72));
            scrim(ui, p, ink, size);
        }
        let r = widgets::restricted_text_field(&mut child, true, &mut s.name.text, widgets::TextPolicy::PrintableNoPipe, |b, _| {
            egui::TextEdit::singleline(b)
                .desired_width(rect.width())
                .char_limit(63)
                .font(font.clone())
                .text_color(p.ink)
                .frame(egui::Frame::NONE)
        })
        .on_hover_text(aurora_i18n::tr!("ui-land-head-rename-tip"));
        // a fine line under it says it can be changed
        if r.hovered() || r.has_focus() {
            let y = r.rect.bottom() - 2.0;
            let ink = if r.has_focus() {
                p.violet_light
            } else {
                p.ink.gamma_multiply(0.35)
            };
            ui.painter().hline(r.rect.x_range(), y, egui::Stroke::new(1.0, ink));
        }
        let pending = s.name.after(&r);
        s.apply_name(world, pending);
        return;
    }
    let font = crate::ui::fonts::semibold_format(&family, size, p.ink);
    let mut job = egui::text::LayoutJob::default();
    job.append(
        &parcel.name,
        0.0,
        egui::TextFormat {
            extra_letter_spacing: -size * 0.011,
            ..font
        },
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width());
    let galley = ui.painter().layout_job(job);
    let pos = pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
    let shown = Rect::from_min_size(pos, galley.size());
    shadowed(ui, p, galley, pos, p.ink);
    let r = ui
        .interact(shown, ui.scope_id().with("land-name"), Sense::click())
        .on_hover_text(parcel.name.clone());
    if r.secondary_clicked() {
        ui.ctx().copy_text(parcel.name.clone());
    }
}

/// Small capitals spread apart (the mockup's captions).
pub(super) fn caps_galley(ui: &egui::Ui, text: &str, size: f32, ink: Color32) -> std::sync::Arc<egui::Galley> {
    let font = crate::ui::fonts::semibold_format(&crate::ui::fonts::semibold(ui.ctx()), size, ink);
    let mut job = egui::text::LayoutJob::default();
    job.append(
        &text.to_uppercase(),
        0.0,
        egui::TextFormat {
            extra_letter_spacing: size * 0.12,
            ..font
        },
    );
    ui.painter().layout_job(job)
}

/// The region line under the name: the region, the place and the rating;
/// the region opens Region / Estate when the agent is in it.
fn region_line(ui: &mut egui::Ui, p: &Palette, v: &View, world: &World, parcel: &ParcelInfo, rect: Rect, ink: Color32) {
    let region = v.region.as_ref().map_or("", |r| r.name.as_str());
    let rating = v.region.as_ref().map_or("", |r| crate::ui::bars::maturity_name(r.sim_access));
    let place = overview::position(overview::point_of(v, parcel, world));
    let text = [region, place.as_str(), rating]
        .into_iter()
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let mut job = egui::text::LayoutJob::simple_singleline(text, egui::FontId::proportional(11.5), ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width());
    let galley = ui.painter().layout_job(job);
    let pos = widgets::row_text_origin(ui.painter(), &galley, rect.left(), rect.center().y);
    let shown = Rect::from_min_size(pos, galley.size());
    shadowed(ui, p, galley, pos, ink);
    if v.same_region
        && ui
            .interact(shown, ui.scope_id().with("land-region"), Sense::click())
            .on_hover_text(aurora_i18n::tr!("ui-land-head-region-tip"))
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
    {
        crate::ui::region::request_open(ui.ctx());
    }
}

/// The window's body. True when the saved music streams changed.
#[allow(clippy::too_many_arguments)]
pub(super) fn show(
    ui: &mut egui::Ui,
    p: &Palette,
    s: &mut LandUi,
    v: &View,
    world: &mut World,
    pics: &Pictures,
    streams: &mut Vec<String>,
    has_xp: bool,
) -> bool {
    let Some(parcel) = v.parcel.clone() else {
        super::no_selection(ui, p);
        return false;
    };
    let width = widgets::floater_backdrop(ui).map_or(ui.available_width() + 24.0, |(_, r)| r.width());
    let size = Size::of(width);
    // a little more room at the sides than the window's own margin: the
    // band's picture runs to the edges, the words and cards stand off it
    let room = ui.available_rect_before_wrap();
    let inner = Rect::from_min_max(pos2(room.left() + SIDE, room.top()), pos2(room.right() - SIDE, room.bottom()));
    ui.allocate_rect(room, Sense::hover());
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(*ui.layout()));
    let ui = &mut child;

    let pages = pages_for(v);
    if !pages.contains(&s.page) {
        s.page = Page::Overview;
    }
    let before = s.page;
    let asked = header(ui, p, s, v, world, &parcel, size, &pages);
    band(ui, p, s, &parcel, ui.min_rect().bottom());
    overview::run_more(ui, s, v, world, &parcel, &asked.more);
    if let Some(page) = asked.page {
        s.page = page;
    }
    s.commit_name_for_transition(before, world);
    if s.page != before {
        ui.ctx().request_repaint();
    }
    ui.add_space(14.0);
    let mut streams_changed = false;
    match s.page {
        Page::Overview => overview::show(ui, p, s, v, world, pics, size),
        Page::Manage => streams_changed = manage::show(ui, p, s, v, world, pics, streams, has_xp, size),
        Page::People => people::show(ui, p, s, v, world, pics, size),
    }
    streams_changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::land::powers;
    use aurora_net::GroupMembership;

    fn member(group: Uuid, powers: u64) -> GroupMembership {
        GroupMembership {
            id: group,
            name: String::new(),
            insignia: Uuid::nil(),
            powers,
            accept_notices: true,
            list_in_profile: true,
            contribution: 0,
        }
    }

    fn view(parcel: ParcelInfo, me: Uuid, groups: Vec<GroupMembership>) -> View {
        View {
            parcel: Some(std::sync::Arc::new(parcel)),
            handle: 0,
            region: None,
            agent: me,
            groups,
            same_region: true,
            now: 0,
        }
    }

    fn leased(owner: Uuid, group: Uuid) -> ParcelInfo {
        ParcelInfo {
            owner_id: owner,
            group_id: group,
            is_group_owned: owner == group,
            status: aurora_net::land::OS_LEASED,
            ..Default::default()
        }
    }

    #[test]
    fn people_is_for_who_manages_only() {
        let (me, group) = (Uuid::from_u128(1), Uuid::from_u128(9));
        let owner = view(leased(me, group), me, Vec::new());
        assert!(pages_for(&owner).contains(&Page::People));
        let officer = view(leased(group, group), me, vec![member(group, powers::LAND_OPTIONS)]);
        assert!(pages_for(&officer).contains(&Page::People));
        let powerless = view(leased(group, group), me, vec![member(group, 0)]);
        assert!(!pages_for(&powerless).contains(&Page::People), "a member without powers");
        let others = view(leased(Uuid::from_u128(5), group), me, Vec::new());
        assert_eq!(pages_for(&others), vec![Page::Overview, Page::Manage]);
    }

    #[test]
    fn the_halo_is_a_core_and_two_eased_bands() {
        let r = Rect::from_min_size(pos2(10.0, 10.0), vec2(100.0, 20.0));
        let rings = [(r, 0.34), (r.expand(6.0), 0.15), (r.expand(14.0), 0.0)];
        let m = scrim_mesh(Color32::BLACK, &rings);
        assert_eq!(m.vertices.len(), 12);
        // a core (2 triangles) and two bands of four quads
        assert_eq!(m.indices.len(), 6 + 2 * 4 * 6);
        assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
        // nothing at its outer edge, so no border shows
        assert!(m.vertices[8..].iter().all(|v| v.color.a() == 0));
    }

    #[test]
    fn the_band_fades_from_sixty_percent_to_nothing() {
        assert!((band_alpha(0.0) - 0.6).abs() < 1e-6);
        assert!((band_alpha(0.5) - 0.15).abs() < 1e-6);
        assert_eq!(band_alpha(1.0), 0.0);
        assert!(band_alpha(0.25) > band_alpha(0.5), "it only lowers");
        assert!((shade_alpha(0.0) - 0.55).abs() < 1e-6);
        assert!((shade_alpha(0.4) - 0.3).abs() < 1e-6);
        assert_eq!(shade_alpha(0.8), 0.0);
    }

    #[test]
    fn the_band_covers_its_rect_and_rounds_the_corners() {
        let p = crate::theme::Theme::default().palette();
        let rect = Rect::from_min_size(pos2(10.0, 20.0), vec2(400.0, 200.0));
        let [picture, shade] = band_meshes(&p, rect, egui::TextureId::default(), [64, 64], 7.0);
        assert_eq!(picture.indices.len(), shade.indices.len());
        assert_eq!(picture.vertices.len() % 6, 0);
        assert!(picture.indices.iter().all(|&i| (i as usize) < picture.vertices.len()));
        // the fringe row above is clear; the first drawn row sits inside the border
        assert!(picture.vertices[..6].iter().all(|v| v.color.a() == 0));
        let first = &picture.vertices[6..12];
        assert_eq!(first[1].pos.y, 21.0, "inside the 1 px border");
        assert!((first[1].pos.x - 17.0).abs() < 0.01, "the top row starts where the round does");
        // the side fringe is clear, every row
        assert!(picture.vertices.chunks(6).all(|row| row[0].color.a() == 0 && row[5].color.a() == 0));
        // the round eases in: the corner rows step in less and less
        let lefts: Vec<f32> = picture.vertices[6..].chunks(6).take(7).map(|row| row[1].pos.x).collect();
        assert!(lefts.windows(2).all(|w| w[1] <= w[0]), "{lefts:?}");
        assert!((lefts[6] - 11.0).abs() < 0.01, "past the round, at the border");
        let last = picture.vertices[picture.vertices.len() - 2].pos;
        assert_eq!(last, pos2(409.0, 220.0));
        assert!(
            picture.vertices.iter().rev().take(6).all(|v| v.color.a() == 0),
            "nothing at the bottom"
        );
    }

    #[test]
    fn a_see_through_picture_blurs_dark() {
        // lilac but fully transparent: the card shows dark there, so does the blur
        let clear = [200_u8, 180, 255, 0].repeat(64 * 32);
        let img = band_image(64, 32, &clear);
        assert!(img.pixels.iter().all(|c| c.r() == 0 && c.g() == 0 && c.b() == 0));
    }

    #[test]
    fn the_band_picture_is_smooth_and_keeps_a_flat_colour() {
        // a flat picture stays flat (the edges repeat, nothing darkens)
        let flat = [200_u8, 100, 50, 255].repeat(64 * 32);
        let img = band_image(64, 32, &flat);
        assert_eq!(img.size, [BAND_SIDE, BAND_SIDE / 2]);
        let first = img.pixels[0];
        assert!(img.pixels.iter().all(|c| *c == first));
        // a hard edge becomes a ramp a few pixels wide
        let mut split = Vec::new();
        for _y in 0..96 {
            for x in 0..96 {
                split.extend_from_slice(if x < 48 { &[0, 0, 0, 255] } else { &[255, 255, 255, 255] });
            }
        }
        let img = band_image(96, 96, &split);
        let row: Vec<u8> = (40..56).map(|x| img.pixels[48 * BAND_SIDE + x].r()).collect();
        assert!(row.windows(2).all(|w| w[0] <= w[1]), "{row:?}");
        assert!(row.iter().filter(|v| **v > 10 && **v < 245).count() >= 6, "{row:?}");
    }

    #[test]
    fn two_layouts_by_width() {
        assert_eq!(Size::of(SIZE.x), Size::Wide);
        assert_eq!(Size::of(800.0), Size::Wide);
        assert_eq!(Size::of(799.0), Size::Compact);
        assert_eq!(Size::of(MIN_SIZE.x), Size::Compact);
    }
}
