//! What each staff mark (`world::staff::Mark`) looks like, for the plates
//! (`paint.rs`) and the windows (`ui/staff.rs`): Linden Lab's stars and
//! shine (`linden.rs`), their tag's words, icon and colors.

use super::{aurora, linden};
use crate::theme::Palette;
use crate::world::staff::Mark;
use egui::{Color32, Mesh, Rect};

/// A mark, with the colour it is drawn in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub mark: Mark,
    /// The Linden colour (Preferences › Colors).
    linden: Color32,
}

impl Look {
    pub fn new(mark: Mark) -> Look {
        Look {
            mark,
            linden: linden::color(),
        }
    }

    /// The tag's words.
    pub fn label(&self) -> &'static str {
        match self.mark {
            Mark::Linden => aurora_i18n::tr!("nameplate-linden-lab"),
        }
    }

    /// What the tag means, under the pointer.
    pub fn tooltip(&self) -> &'static str {
        match self.mark {
            Mark::Linden => aurora_i18n::tr!("nameplate-linden-lab-tooltip"),
        }
    }

    /// The tag's icon: the verified rosette for Linden Lab.
    pub fn icon(&self) -> &'static str {
        match self.mark {
            Mark::Linden => "rosette-discount-check-filled",
        }
    }

    /// The color of the `i`th of `n` letters of the tag at `t`.
    pub fn letter(&self, p: &Palette, i: usize, n: usize, t: f32) -> Color32 {
        match self.mark {
            Mark::Linden => linden::letter_color(p, self.linden, i, n, t),
        }
    }

    /// The icon's color at `t`.
    pub fn icon_color(&self, p: &Palette, t: f32) -> Color32 {
        self.letter(p, 0, 2, t)
    }

    /// The border's color `s` of the way around (0..1) at `t`.
    pub fn edge(&self, p: &Palette, s: f32, t: f32) -> Color32 {
        match self.mark {
            Mark::Linden => linden::edge(p, self.linden, s, t),
        }
    }

    /// The light over a plate's top edge: rising stars.
    pub fn above(&self, mesh: &mut Mesh, p: &Palette, rect: Rect, t: f32, alpha: f32) {
        match self.mark {
            Mark::Linden => linden::stars(mesh, p, self.linden, rect, t, alpha),
        }
    }

    /// A plate's border, `width` points inside its edge, over its halo.
    #[allow(clippy::too_many_arguments)]
    pub fn border(&self, mesh: &mut Mesh, p: &Palette, rect: Rect, ppp: f32, t: f32, alpha: f32, width: f32, scale: f32) {
        aurora::border(mesh, rect, ppp, alpha, width, scale, |s| self.edge(p, s, t));
    }

    /// The tag's surface at `rect`: `fill` inside the border.
    #[allow(clippy::too_many_arguments)]
    pub fn tag(&self, mesh: &mut Mesh, p: &Palette, rect: Rect, radius: f32, ppp: f32, t: f32, fill: Color32, alpha: f32, width: f32) {
        aurora::tag(mesh, rect, radius, ppp, fill, alpha, width, |s| self.edge(p, s + 0.25, t));
    }

    /// The light over a profile's banner: stars twinkling all over it.
    pub fn banner(&self, mesh: &mut Mesh, p: &Palette, banner: Rect, t: f32) {
        match self.mark {
            Mark::Linden => linden::starfield(mesh, p, self.linden, banner, t, 26.0),
        }
    }
}
