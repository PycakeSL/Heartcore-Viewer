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
//! saved toolbars stay valid; the others take Firestorm's.

/// One command of the catalogue.
pub struct Command {
    pub id: &'static str,
    /// Tabler icon, or one of the skin's aliases.
    pub icon: &'static str,
    /// The i18n key of its label.
    pub key: &'static str,
}

macro_rules! commands {
    ($( $id:literal, $icon:literal, $key:literal; )*) => {
        &[$(Command { id: $id, icon: $icon, key: $key },)*]
    };
}

/// Every command, in no particular order (the window sorts them by their
/// label in the interface's language, like LLFloaterToybox::postBuild).
pub const COMMANDS: &[Command] = commands![
    // Aurora's toolbar before PR 6
    "conversations", "Command_Chat_Icon", "common-conversations";
    "speak", "Command_Speak_Icon", "ui-skin-speak";
    "move", "Command_Move_Icon", "controls-movement-title";
    "view", "video-filled", "controls-camera-title";
    "mouselook", "Command_View_Icon", "common-mouselook-m";
    "people", "Command_People_Icon", "common-people";
    "friends", "Command_People_Icon", "common-friends";
    "inventory", "Command_Inventory_Icon", "common-inventory";
    "gestures", "Command_Gestures_Icon", "gesture-title";
    "appearance", "Command_Appearance_Icon", "common-appearance";
    "search", "Command_Search_Icon", "search-title";
    "places", "Command_Places_Icon", "common-places";
    "snapshot", "Command_Snapshot_Icon", "photo-title";
    "worldmap", "Command_Map_Icon", "common-world-map";
    "minimap", "Command_MiniMap_Icon", "common-mini-map";
    "sit", "groundsit", "extra-sit-on-ground-stand-up";
    "ao", "AO", "ao-title";
    "preferences", "Command_Preferences_Icon", "common-preferences";
    "fly", "plane-tilt-filled", "extra-fly-land-f";
    "home", "home-filled", "common-go-home";
    // Firestorm's, on what Aurora already does
    "aboutland", "info-circle-filled", "common-about-land";
    "build", "Command_Build_Icon", "common-build";
    "profile", "user-filled", "toolbar-command-profile";
    "reporter", "flag-filled", "report-abuse-title";
    "regioninfo", "building-castle", "region-title";
    "teleport_history", "history", "common-teleport-history";
    "landmark_here", "star-filled", "toolbar-command-landmark-here";
    "marketplacelistings", "tag-filled", "marketplace-listings-menu";
    "myenvironments", "Command_Environments_Icon", "toolbar-command-environments";
    "radar", "radar", "toolbar-command-radar";
    "block_list", "ban", "toolbar-command-block-list";
    "contact_sets", "users-group", "toolbar-command-contact-sets";
    "stop_animations", "player-stop-filled", "ui-context-stop-animations";
    "snapshot_to_disk", "device-floppy-filled", "toolbar-command-snapshot-to-disk";
    "beacons", "bulb-filled", "toolbar-command-beacons";
    // Aurora's own: the interface hidden but the chat (#859)
    "immersive", "maximize", "ui-bars-immersive";
    "name_tags", "label-filled", "ui-bars-immersive-hide-tags";
    // Aurora's own: Show User Interface and Show HUDs as buttons (the Legacy
    // Viewer has them in its menus only)
    "hide_interface", "eye-off", "ui-bars-hide-interface";
    "huds", "device-desktop-filled", "ui-bars-immersive-hide-huds";
    // Aurora's own: the photo reel's quick view, the session's photos
    // Build and Me menu commands that can be added directly to a toolbar.
    // the build window's five tools, "Build - " and its tool's name, with
    // the window's icons (build/ui/layout.rs)
    "build_edit", "pointer-filled", "toolbar-command-build-tool-edit";
    "build_land", "mountain-filled", "toolbar-command-build-tool-land";
    "import", "file-upload-filled", "import-menu";
    "buy_currency", "coin-filled", "currency-menu";
    "experiences", "flask-filled", "ui-experiences-title";
    "stand_up", "man-filled", "common-stand-up";
    "fly_override", "plane-departure-filled", "ui-bars-fly-override";
    "quickjump", "arrow-big-up-lines-filled", "ui-bars-quickjump";
    // Aurora's own: the viewer steps back for a game (app/gaming_mode.rs)
    "gaming_mode", "device-gamepad-2-filled", "toolbar-command-gaming-mode";
    // Firestorm's, not in Aurora yet
    "destinations", "map-2", "toolbar-command-destinations";
    "picks", "heart-filled", "toolbar-command-picks";
    "RFO", "user-check", "toolbar-command-friends-only";
    "voice", "Command_Voice_Icon", "toolbar-command-voice";
    "quickprefs", "adjustments-filled", "toolbar-command-quickprefs";
    "graphics_preferences", "settings-filled", "ui-bars-graphics-preferences";
    "webbrowser", "world-filled", "toolbar-command-web-browser";
    "areasearch", "zoom-scan-filled", "toolbar-command-area-search";
    "settings_debug", "terminal-2", "toolbar-command-debug-settings";
    "soundexplorer", "music", "toolbar-command-sound-explorer";
    "assetblacklist", "shield-off", "toolbar-command-asset-blacklist";
    "phototools", "camera-cog", "toolbar-command-phototools";
    "pose_stand", "man-filled", "toolbar-command-pose-stand";
    "conversation_log", "file-text-filled", "toolbar-command-conversation-log";
    "movelock", "lock-filled", "movelock-title";
    "resync_animations", "refresh", "toolbar-command-resync-animations";
    "group_titles", "tags-filled", "toolbar-command-group-titles";
    "wearable_favorites", "hanger-2-filled", "toolbar-command-wearable-favorites";
    "omnifilter", "filter-filled", "toolbar-command-omnifilter";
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
    "edit_particles",
    "movelock_options",
    "menu:common-me/movelock-options",
    "menu:common-advanced/quiet",
    "menu:common-build/ui-bars-edit-particles",
    "menu:toolbar-interface-edit",
    "menu:toolbar-title",
    "menu:common-me/toolbar-title",
    // Aurora's commands Heartcore does not have (docs/SCOPE.md)
    "360capture",
    "ao_mini",
    "aurora_menu",
    "avatar",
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
    "favorites",
    "flickr",
    "gridstatus",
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
    "menu:common-advanced/console",
    "menu:common-advanced/graphics",
    "menu:common-advanced/perf",
    // the menu keeps its entry: only the button is gone
    "menu:common-me/ao_mini",
    "menu:common-world/360capture",
    "menu:common-world/common-mouselook-m",
    "menu:common-build/avatar-studio-title",
    "menu:common-build/blender-live-title",
    "menu:common-build/ik-edit-title",
    "menu:common-build/poser-title",
    "menu:common-help/bug-title",
    "menu:common-help/grid_status",
    "menu:common-help/help-server-release-notes",
    "menu:common-help/ui-bars-wiki",
    "menu:common-help/update-check",
    "menu:common-me/tracker",
    "menu:common-me/ui-bars-avatar-welcome-pack",
    "menu:common-world/common-environment/ui-bars-aurora-weather",
    "menu:common-world/photo_roll",
    "menu:common-world/snapshot_to_disk",
    "menu:common-world/linden-home-menu",
    "menu:common-world/toolbar-command-region-tracker",
    "menu:common-world/ui-bars-immersive-hide-tags",
    "menu:common-world/ui-bars-reset-camera-esc",
    "menu:ui-bars-communicate/gesture-title",
    "menu:ui-options-rlva/rlva-menu-preferences",
    "menu:ui-options-rlva/rlva-selftest",
];

/// What Aurora's bars held besides buttons: the blocks of the top bar and
/// the chat field, which have one place in Heartcore, the separators and the
/// drawers. And the entries of Build › Import: the toolbar has one button for
/// them, Import.
const RETIRED_PREFIXES: &[&str] = &[
    "bar_",
    "divider:",
    "drawer:",
    "import_",
    // the buttons made of landmarks and environments
    "item:",
    "separator:",
    "toolbar_",
    "menu:common-advanced/admin-menu",
    "menu:common-advanced/god-mode-",
    "menu:common-advanced/render-features-menu",
    "menu:common-advanced/render-types-menu",
    "menu:common-build/import-types",
    // Inventory and Gestures are in Me
    "menu:common-contents",
    // the four choices are in Preferences
    "menu:common-me/ui-options-double-click-ground",
    "menu:common-world/ui-options-hover-tips",
    "menu:vehicle-menu",
];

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
