//! The built-in look of the interface: theme (`theme.rs`), icons
//! (`icons.rs`) and the bars' first layout.

use super::icons::Icons;
use crate::theme::Theme;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolButton {
    /// Icon file name without extension.
    pub icon: String,
    /// Command identifier (see `Command`).
    pub command: String,
    pub tooltip: String,
}

#[derive(Debug, Clone)]
pub struct Layout {
    pub toolbar: Vec<ToolButton>,
    pub nav_bar_height: f32,
    pub bottom_bar_height: f32,
}

fn tb(icon: &str, command: &str, tooltip: &str) -> ToolButton {
    ToolButton {
        icon: icon.into(),
        command: command.into(),
        tooltip: tooltip.into(),
    }
}

impl Default for Layout {
    fn default() -> Self {
        Layout {
            toolbar: vec![
                tb("Command_Chat_Icon", "conversations", aurora_i18n::tr!("common-conversations")),
                tb("Command_Speak_Icon", "speak", aurora_i18n::tr!("ui-skin-speak")),
                tb("Command_Move_Icon", "move", aurora_i18n::tr!("controls-movement-title")),
                tb("video-filled", "view", aurora_i18n::tr!("controls-camera-title")),
                tb("Command_View_Icon", "mouselook", aurora_i18n::tr!("common-mouselook-m")),
                tb("Command_People_Icon", "people", aurora_i18n::tr!("common-people")),
                // The texture library stays in the catalogue (Customize) but is
                // not on the default bar: skins/default/toolbars.xml of the
                // Legacy Viewer has no such button.
                tb("Command_Inventory_Icon", "inventory", aurora_i18n::tr!("common-inventory")),
                tb("Command_Gestures_Icon", "gestures", aurora_i18n::tr!("gesture-title")),
                tb("Command_Appearance_Icon", "appearance", aurora_i18n::tr!("common-appearance")),
                tb("Command_Search_Icon", "search", aurora_i18n::tr!("search-title")),
                tb("Command_Places_Icon", "places", aurora_i18n::tr!("common-places")),
                tb("Command_Snapshot_Icon", "snapshot", aurora_i18n::tr!("photo-title")),
                tb("Command_Map_Icon", "worldmap", aurora_i18n::tr!("common-world-map")),
                tb("Command_MiniMap_Icon", "minimap", aurora_i18n::tr!("common-mini-map")),
                tb("groundsit", "sit", aurora_i18n::tr!("extra-sit-on-ground-stand-up")),
                tb("lock-filled", "movelock", aurora_i18n::tr!("movelock-title")),
                tb("AO", "ao", aurora_i18n::tr!("ao-title")),
                tb("Command_Preferences_Icon", "preferences", aurora_i18n::tr!("common-preferences")),
            ],
            nav_bar_height: 24.0,
            bottom_bar_height: 30.0,
        }
    }
}

/// The look of the interface: its theme, its bars and its icons.
pub struct Skin {
    pub theme: Theme,
    pub layout: Layout,
    pub icons: Icons,
}

impl Skin {
    pub fn new(ctx: &egui::Context, font_scale: f32) -> Skin {
        let theme = Theme::default();
        theme.apply(ctx, font_scale);
        Skin {
            theme,
            layout: Layout::default(),
            icons: Icons::load(ctx),
        }
    }
}
