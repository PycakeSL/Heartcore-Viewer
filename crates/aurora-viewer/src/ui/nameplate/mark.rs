//! The tag of a staff mark (`world::staff::Mark`): its words, icon and
//! colors, for the plates (`paint.rs`) and the windows (`ui/staff.rs`), and
//! its measurements over the top left edge of a full or compact plate.
//!
//! The Legacy Viewer has no staff mark but the Linden color of the names.

use crate::theme::Palette;
use crate::world::staff::Mark;
use egui::Color32;

/// The tag, in mockup pixels: its height, padding, icon, the gap between
/// the icon and the text, and the text's size.
pub const TAG_HEIGHT: f32 = 17.0;
pub const TAG_PAD: f32 = 7.0;
pub const TAG_ICON: f32 = 11.0;
pub const TAG_GAP: f32 = 4.0;
pub const TAG_TEXT: f32 = 10.5;
/// How far the tag's middle stands above the plate's top edge: it floats
/// mostly outside, clear of the name.
pub const TAG_RISE: f32 = 3.0;

/// Width of the tag around a text `text` points wide, at `scale`.
pub fn tag_width(text: f32, scale: f32) -> f32 {
    (2.0 * TAG_PAD + TAG_ICON + TAG_GAP) * scale + text
}

/// A mark, with the color its tag is drawn in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    mark: Mark,
    color: Color32,
}

impl Look {
    pub fn new(mark: Mark) -> Look {
        let colors = crate::ui::colors::get();
        let color = match mark {
            // the color of their names (Preferences › Colors)
            Mark::Linden => colors.tag_linden,
        };
        Look {
            mark,
            color: crate::ui::colors::c(color).to_opaque(),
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

    /// The color of the tag's words and icon.
    pub fn ink(&self, p: &Palette) -> Color32 {
        self.color.lerp_to_gamma(p.ink, 0.3)
    }

    /// The color of the tag's border.
    pub fn edge(&self) -> Color32 {
        self.color.gamma_multiply(0.85)
    }
}
