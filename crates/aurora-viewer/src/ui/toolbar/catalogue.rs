// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llfloatertoybox.cpp, newview/llfloatertoybox.h
//     Copyright (C) 2011, Linden Research, Inc.
//     originally LGPL 2.1 only
//   newview/app_settings/commands.xml
//     Copyright (C) Linden Research, Inc. and The Phoenix Firestorm Project, Inc.
//     originally the sources' LICENSE (LGPL 2.1)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The commands of the "Toolbar buttons" window: Firestorm's toybox
//! (indra/newview/app_settings/commands.xml, the commands with
//! `available_in_toybox`, originally LGPL 2.1) and Aurora's own (friends,
//! home, favourites, immersive mode). Aurora keeps its command names where it had one
//! (`conversations` for Firestorm's `chat`, `worldmap` for `map`…), so that
//! saved toolbars stay valid; the others take Firestorm's. A command Aurora
//! cannot run yet stays in the list, dimmed, with "Not available in Aurora
//! yet" (the human's decision of 2026-10-15).

use crate::imports::Choice;

/// One command of the catalogue.
pub struct Command {
    pub id: &'static str,
    /// Tabler icon, or one of the skin's aliases.
    pub icon: &'static str,
    /// The i18n key of its label.
    pub key: &'static str,
    /// Aurora runs it (`bars::run_command`).
    pub ready: bool,
}

macro_rules! commands {
    ($( $id:literal, $icon:literal, $key:literal, $ready:expr; )*) => {
        &[$(Command { id: $id, icon: $icon, key: $key, ready: $ready },)*]
    };
}

/// Every command, in no particular order (the window sorts them by their
/// label in the interface's language, like LLFloaterToybox::postBuild).
pub const COMMANDS: &[Command] = commands![
    "import_texture", "photo-filled", "toolbar-import-textures", true;
    "import_sound", "file-music-filled", "toolbar-import-sounds", true;
    "import_animation", "run", "toolbar-import-animations", true;
    "import_material", "droplet-filled", "toolbar-import-materials", true;
    "import_mesh", "cube-3d-sphere", "toolbar-import-meshes", true;
    "import_local", "eye-filled", "toolbar-import-local", true;
    "import_advanced", "adjustments-filled", "toolbar-import-advanced", true;
    "import_settings", "settings-filled", "toolbar-import-settings", true;
    // Aurora's toolbar before PR 6
    "conversations", "Command_Chat_Icon", "common-conversations", true;
    "speak", "Command_Speak_Icon", "ui-skin-speak", true;
    "move", "Command_Move_Icon", "controls-movement-title", true;
    "view", "video-filled", "controls-camera-title", true;
    "mouselook", "Command_View_Icon", "common-mouselook-m", true;
    "people", "Command_People_Icon", "common-people", true;
    "friends", "Command_People_Icon", "common-friends", true;
    "inventory", "Command_Inventory_Icon", "common-inventory", true;
    "gestures", "Command_Gestures_Icon", "gesture-title", true;
    "appearance", "Command_Appearance_Icon", "common-appearance", true;
    "search", "Command_Search_Icon", "search-title", true;
    "places", "Command_Places_Icon", "common-places", true;
    "snapshot", "Command_Snapshot_Icon", "photo-title", true;
    "worldmap", "Command_Map_Icon", "common-world-map", true;
    "minimap", "Command_MiniMap_Icon", "common-mini-map", true;
    "sit", "groundsit", "extra-sit-on-ground-stand-up", true;
    "ao", "AO", "ao-title", true;
    "preferences", "Command_Preferences_Icon", "common-preferences", true;
    "fly", "plane-tilt-filled", "extra-fly-land-f", true;
    "home", "home-filled", "common-go-home", true;
    "favorites", "bookmarks-filled", "common-favorites", true;
    // Firestorm's, on what Aurora already does
    "aboutland", "info-circle-filled", "common-about-land", true;
    "build", "Command_Build_Icon", "common-build", true;
    "profile", "user-filled", "toolbar-command-profile", true;
    "reporter", "flag-filled", "report-abuse-title", true;
    "regioninfo", "building-castle", "region-title", true;
    "teleport_history", "history", "common-teleport-history", true;
    "landmark_here", "star-filled", "toolbar-command-landmark-here", true;
    "marketplacelistings", "tag-filled", "marketplace-listings-menu", true;
    "myenvironments", "Command_Environments_Icon", "toolbar-command-environments", true;
    "radar", "radar", "toolbar-command-radar", true;
    "block_list", "ban", "toolbar-command-block-list", true;
    "contact_sets", "users-group", "toolbar-command-contact-sets", true;
    "stop_animations", "player-stop-filled", "ui-context-stop-animations", true;
    "snapshot_to_disk", "device-floppy-filled", "toolbar-command-snapshot-to-disk", true;
    "beacons", "bulb-filled", "toolbar-command-beacons", true;
    // Aurora's own: the interface hidden but the chat (#859)
    "immersive", "maximize", "ui-bars-immersive", true;
    "name_tags", "label-filled", "ui-bars-immersive-hide-tags", true;
    // Aurora's own: Show User Interface and Show HUDs as buttons (the Legacy
    // Viewer has them in its menus only)
    "hide_interface", "eye-off", "ui-bars-hide-interface", true;
    "huds", "device-desktop-filled", "ui-bars-immersive-hide-huds", true;
    // Aurora's own: the photo reel's quick view, the session's photos
    // Build and Me menu commands that can be added directly to a toolbar.
    // the build window's five tools, "Build - " and its tool's name, with
    // the window's icons (build/ui/layout.rs)
    "build_edit", "pointer-filled", "toolbar-command-build-tool-edit", true;
    "build_land", "mountain-filled", "toolbar-command-build-tool-land", true;
    "edit_particles", "sparkles-filled", "ui-bars-edit-particles", true;
    "import", "file-upload-filled", "import-menu", true;
    "buy_currency", "coin-filled", "currency-menu", true;
    "experiences", "flask-filled", "ui-experiences-title", true;
    "stand_up", "man-filled", "common-stand-up", true;
    "fly_override", "plane-departure-filled", "ui-bars-fly-override", true;
    "movelock_options", "lock-cog", "movelock-options", true;
    "quickjump", "arrow-big-up-lines-filled", "ui-bars-quickjump", true;
    // Aurora's own: the viewer steps back for a game (app/gaming_mode.rs)
    "gaming_mode", "device-gamepad-2-filled", "toolbar-command-gaming-mode", true;
    // Firestorm's, not in Aurora yet
    "avatar", "user-circle", "toolbar-command-avatar", true;
    "destinations", "map-2", "toolbar-command-destinations", true;
    "picks", "heart-filled", "toolbar-command-picks", true;
    "RFO", "user-check", "toolbar-command-friends-only", true;
    "gridstatus", "building-broadcast-tower-filled", "toolbar-command-grid-status", true;
    "voice", "Command_Voice_Icon", "toolbar-command-voice", true;
    "quickprefs", "adjustments-filled", "toolbar-command-quickprefs", true;
    "graphics_preferences", "settings-filled", "ui-bars-graphics-preferences", true;
    "webbrowser", "world-filled", "toolbar-command-web-browser", true;
    "areasearch", "zoom-scan-filled", "toolbar-command-area-search", true;
    "settings_debug", "terminal-2", "toolbar-command-debug-settings", true;
    "soundexplorer", "music", "toolbar-command-sound-explorer", true;
    "assetblacklist", "shield-off", "toolbar-command-asset-blacklist", true;
    "phototools", "camera-cog", "toolbar-command-phototools", true;
    "pose_stand", "man-filled", "toolbar-command-pose-stand", true;
    "conversation_log", "file-text-filled", "toolbar-command-conversation-log", true;
    "movelock", "lock-filled", "movelock-title", true;
    "resync_animations", "refresh", "toolbar-command-resync-animations", true;
    "group_titles", "tags-filled", "toolbar-command-group-titles", true;
    "wearable_favorites", "hanger-2-filled", "toolbar-command-wearable-favorites", true;
    "omnifilter", "filter-filled", "toolbar-command-omnifilter", true;
];

impl Command {
    pub fn label(&self) -> &'static str {
        aurora_i18n::text(self.key)
    }

    pub fn label_in(&self, language: &str) -> &'static str {
        aurora_i18n::text_in(language, self.key)
    }
}

/// Commands the Legacy Viewer dropped: only stale entries of its skins'
/// toolbars.xml name them, and it skips them. A saved layout (older Aurora,
/// imported) that still has one drops it, with no empty button.
/// "Toolbar buttons" and its main menu entry's copies are no button: the
/// buttons' right click opens that window.
const RETIRED: &[&str] = &[
    "howto",
    "edit_interface",
    "menu:toolbar-interface-edit",
    "menu:toolbar-title",
    "menu:common-me/toolbar-title",
    // Aurora's commands Heartcore does not have (docs/SCOPE.md)
    "360capture",
    "ao_mini",
    "aurora_menu",
    "avatar_align",
    "avatar_studio",
    "blender_live",
    "build_create",
    "build_focus",
    "build_grab",
    "defaultchatbar",
    "director",
    "discord",
    "face_nearest_avatar",
    "flickr",
    "ik_edit",
    "inventory_dual",
    "location_bar",
    "money_tracker",
    "movement",
    "movement_enhancer",
    "performance",
    "photo_roll",
    "phototools_view",
    "poser",
    "primfeed",
    "regiontracker",
    "report_bug",
    "rlva",
    "second_camera",
    "statistics",
    "texture_library",
    "vr_view",
    "water_walk",
    "weather",
    "menu:common-advanced/perf",
    // the menu keeps its entry: only the button is gone
    "menu:common-me/ao_mini",
    "menu:common-world/360capture",
    "menu:common-build/avatar-studio-title",
    "menu:common-build/blender-live-title",
    "menu:common-build/ik-edit-title",
    "menu:common-build/poser-title",
    "menu:common-contents/ui-bars-message-of-the-day",
    "menu:common-help/bug-title",
    "menu:common-help/ui-bars-wiki",
    "menu:common-help/update-check",
    "menu:common-me/tracker",
    "menu:common-world/common-environment/ui-bars-aurora-weather",
    "menu:common-world/photo_roll",
    "menu:common-world/toolbar-command-region-tracker",
];

/// What Aurora's bars held besides buttons: the blocks of the top bar and
/// the chat field, which have one place in Heartcore, the separators and the
/// drawers.
const RETIRED_PREFIXES: &[&str] = &["bar_", "divider:", "drawer:", "separator:", "toolbar_", "menu:vehicle-menu"];

/// Whether `id` names a command that no longer exists.
pub fn retired(id: &str) -> bool {
    RETIRED.contains(&id) || RETIRED_PREFIXES.iter().any(|prefix| id.starts_with(prefix))
}

/// The catalogue's entry of a command.
pub fn find(id: &str) -> Option<&'static Command> {
    // Preserve saved Firestorm-command layouts without listing two lock buttons.
    let id = if id == "move_lock" { "movelock" } else { id };
    COMMANDS.iter().find(|c| c.id == id)
}

/// Whether Aurora runs `id`: every command a skin brings is taken as one.
pub fn ready(id: &str) -> bool {
    find(id).is_none_or(|c| c.ready)
}

/// The commands that open the import window for one type of file.
const IMPORTS: [(&str, Choice); 6] = [
    ("import_texture", Choice::Texture),
    ("import_sound", Choice::Sound),
    ("import_animation", Choice::Animation),
    ("import_material", Choice::Material),
    ("import_mesh", Choice::Mesh),
    ("import_local", Choice::Local),
];

pub fn import_choice(command: &str) -> Option<Choice> {
    IMPORTS.iter().find(|(id, _)| *id == command).map(|(_, choice)| *choice)
}
