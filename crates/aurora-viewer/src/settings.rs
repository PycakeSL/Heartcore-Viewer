// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   llcrashlogger/llcrashlogger.cpp, llwebrtc/llwebrtc.cpp,
//   newview/fsfloaterimcontainer.cpp, newview/fsfloaterimcontainer.h,
//   newview/fspanellogin.cpp, newview/fspanellogin.h, newview/llagent.cpp,
//   newview/llagent.h, newview/lldrawpoolalpha.cpp, newview/lldrawpoolalpha.h,
//   newview/llfloatercamera.cpp, newview/llfloatercamera.h,
//   newview/llfloaterworldmap.cpp, newview/llfloaterworldmap.h,
//   newview/llmoveview.h, newview/llmutelist.h, newview/llnetmap.cpp,
//   newview/llnetmap.h, newview/llpaneleditwearable.cpp,
//   newview/llpanelvoicedevicesettings.cpp,
//   newview/llpanelvoicedevicesettings.h, newview/llscreenchannel.cpp,
//   newview/llscreenchannel.h, newview/llvieweraudio.cpp,
//   newview/llviewerinput.cpp, newview/llviewerjoystick.cpp,
//   newview/llviewerjoystick.h, newview/llvoavatar.cpp, newview/llvoavatar.h,
//   newview/llweb.cpp, newview/llweb.h
//     Copyright (C) 2001-2023, Linden Research, Inc.
//     originally LGPL 2.1 only
//   newview/fsfloaternearbychat.cpp, newview/fsnearbychatcontrol.cpp,
//   newview/fsnearbychatcontrol.h
//     Copyright (C) 2010, Linden Research, Inc.
//     Copyright (C) 2012, Zi Ree @ Second Life
//     originally LGPL 2.1 only
//   newview/app_settings/settings.xml, newview/skins/default/colors.xml,
//   newview/skins/default/toolbars.xml,
//   newview/skins/default/xui/en/floater_camera.xml,
//   newview/skins/default/xui/en/floater_fs_money_tracker.xml,
//   newview/skins/default/xui/en/floater_moveview.xml,
//   newview/skins/default/xui/en/floater_pay.xml,
//   newview/skins/default/xui/en/floater_preferences_proxy.xml,
//   newview/skins/default/xui/en/floater_region_restarting.xml,
//   newview/skins/default/xui/en/floater_snapshot.xml,
//   newview/skins/default/xui/en/menu_conversation_log_view.xml,
//   newview/skins/default/xui/en/menu_hide_navbar.xml,
//   newview/skins/default/xui/en/panel_preferences_UI.xml,
//   newview/skins/default/xui/en/panel_preferences_graphics1.xml,
//   newview/skins/default/xui/en/panel_preferences_sound.xml,
//   newview/skins/default/xui/en/panel_volume_pulldown.xml
//     Copyright (C) Linden Research, Inc. and The Phoenix Firestorm Project, Inc.
//     originally the sources' LICENSE (LGPL 2.1)
//     with changes by Ansariel Hiller (FS:Ansariel, about 40 options),
//     PanteraPolnocy (FS:PP, menu, IM and notice options), Cinder Roxley
//     (FS:CR, flashing, mini-map, names, pose stand, stream list and
//     timestamp options), Beq Janus (FS:Beq, turn speed, rigged alpha
//     debug, environment and teleport options; sounds auto-unmute after a
//     patch by Rebecca Ashbourne), Liny Odell (FS:LO, home page, chat
//     window, Growl and teleport cancel options), Hecklezz (FS:TJ, help
//     buttons and IM opacity), minerjr (FS:minerjr, floating text
//     background), Kadah Coba (FS:KC, object IM flash, group notices in the
//     IM log), Zi Ree (FS:Zi, default Bento pose), Tonya Souther (FS:TS,
//     legacy names in tags), Selo Jacobus (FIRE-2434, unnamed objects
//     marked), Tinker (FS:TP, outfit list sort order), Holy Gavenkrantz
//     (patch provided, optional gesture completion), Satomi Ahn (patch
//     provided, name prediction), Zwagoth Klaar (patch provided, large
//     surface protection) and Arrehn Oberlander (FIRE-713, that protection
//     off by default)
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! Persistent user settings (JSON in the platform config directory).
//! Passwords are never stored.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub mod area_search;
pub mod autoresponse_account;
pub mod autotune;
pub mod backup;
mod chat_log;
pub mod draw_stepping;
mod hover_height;
pub mod interface_account;
pub mod registry;
pub mod stream_list;
mod test_hold;

/// Which floating texts get a background (FSHudTextShowBackground: off,
/// the hovered object's only, all).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum FloatingTextBackground {
    #[default]
    Off,
    Hovered,
    All,
}

/// A blocked resident's nearby chat (FSShowMutedChatHistory, fsfloaternearbychat.cpp):
/// hidden as in the Legacy Viewer by default; or kept in the nearby chat's
/// history only, either folded into one "n messages hidden" row that opens
/// on a click, or greyed, as the Legacy Viewer's option shows them. Never
/// above the chat bar, in a sound, an alert or an unread count.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum BlockedChat {
    #[default]
    Hidden,
    Collapsed,
    Greyed,
}

/// What shows and hides the recent emojis' row from the chat fields
/// (Preferences › Chat; the human's request, 2026-12-01): a right click on
/// the emoji button, with no arrow (the default, the human's choice of
/// 2026-12-03); the small arrow before the emoji button, as the Legacy
/// Viewer always draws its `emoji_recent_panel_toggle_btn`; or neither, the
/// row left to the Preferences switches. The right click and neither are
/// Aurora's, not in the Legacy Viewer.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum RecentEmojisToggle {
    #[default]
    RightClick,
    Arrow,
    Off,
}

/// How the Conversations window looks (Preferences › Chat): Aurora's
/// workspace (the default: a column of conversations, messages grouped by
/// author with their picture, `ui/chat/workspace.rs`), its compact variant (one
/// row per message, no pictures), or a messenger's bubbles
/// (`ui/chat/bubbles.rs`).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ChatStyle {
    /// (the lines of Firestorm's conversations, "Legacy" in older settings,
    /// are gone)
    #[default]
    #[serde(alias = "Legacy")]
    Aurora,
    Compact,
    Bubbles,
}

impl ChatStyle {
    /// Aurora's workspace (column, head, members, call stage): the two
    /// first styles. The others keep the window of tabs.
    pub fn workspace(self) -> bool {
        matches!(self, ChatStyle::Aurora | ChatStyle::Compact)
    }
}

/// Nearby chat belongs to the layout, unlike account-specific IM sessions.
/// Hidden keeps its detached window available to the nearby-chat button.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum NearbyChatWindow {
    #[default]
    Docked,
    Detached,
    Hidden,
}

/// Where the thumbnails of the open conversations stand (Preferences ›
/// Chat, `ui/chat/thumbnails.rs`): the Legacy Viewer's IM chiclets, shown
/// unless `FSDisableIMChiclets`. Beside the chat bar by default (the human's
/// choice of 2026-10-26; the Legacy Viewer keeps them at the top right).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ChatThumbnails {
    Off,
    #[default]
    ChatBar,
    TopRight,
}

/// How the Conversations list of the workspace styles marks a conversation with
/// unread messages, wide or narrowed to its rail of pictures (Preferences ›
/// Chat, `ui/chat/sidebar.rs`). Aurora's own list: Firestorm's tabs keep
/// their flash colour until read (FSFloaterIMContainer::startFlashingTab).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum UnreadMark {
    /// A short tick against the list's left edge.
    #[default]
    Tick,
    /// A grey wash behind the whole entry, rising and falling as a message
    /// arrives, then faint with no edge until read.
    Pulse,
    /// A grey glow round the entry's picture, the same way.
    Glow,
}

/// Which way the nearby chat lines over the world stand from the chat bar
/// they follow (Preferences › Chat, `ui::chat::LinesPlace`). Aurora's own:
/// the Legacy Viewer's console stays at the bottom left, its chat bar too.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ChatLinesDirection {
    /// Above the bar, or under it when there is more room there (a bar
    /// moved to the top of the screen).
    #[default]
    Auto,
    Up,
    Down,
}

/// The nearby chat bar (Preferences › Chat, #2696): at the bottom always,
/// only while it is used (the Legacy Viewer's `AutohideChatBar`, #1009), or
/// never, the Nearby tab of the Conversations window taking its place
/// (Aurora's: there Enter always shows the bar, `start_chat` in
/// indra/newview/llviewerinput.cpp).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ChatBar {
    #[default]
    Always,
    WhenTyping,
    ConversationsOnly,
}

impl ChatBar {
    /// The bar is not always on screen: the default dock keeps the
    /// Conversations button.
    pub fn hides(self) -> bool {
        self != ChatBar::Always
    }
}

/// Where web pages open, like `PreferredBrowserBehavior` and
/// `LLWeb::useExternalBrowser` in the Legacy Viewer.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum BrowserBehavior {
    SystemForAll,
    #[default]
    BuiltInForSecondLife,
    BuiltInForAll,
}

/// Where the islands show the favourites (Preferences › Interface,
/// "Favourites access"): a button of the place island and its menu (the
/// default), a row of pills under the islands, or a button of the dock and
/// its grid (`ui/bars/favorites.rs`).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum FavoritesAccess {
    #[default]
    Menu,
    Row,
    Dock,
}

/// What the system island shows (its right click, "Show in island"),
/// as Firestorm's status bar menu shows or hides its parts
/// (menu_hide_navbar.xml); all shown by default.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct SystemIsland {
    pub clock: bool,
    pub ping: bool,
    pub fps: bool,
    /// Media, music and volume.
    pub media: bool,
    /// The time the bars' clock shows; a left click on it switches to the
    /// other (#453, `ui/bars/clock.rs`).
    #[serde(deserialize_with = "clock_zone_or_slt")]
    pub clock_zone: ClockZone,
    /// The clock's seconds (the Legacy Viewer's FSStatusBarTimeFormat
    /// "Seconds" formats); on, as Aurora's clock always showed them.
    pub clock_seconds: bool,
    /// 12 or 24 hours, by default as the system's regional format.
    pub clock_format: ClockFormat,
}

/// A saved clock time: UTC, a choice of the clock's first version, and
/// anything unknown fall back to SLT rather than failing the whole file.
fn clock_zone_or_slt<'de, D: serde::Deserializer<'de>>(d: D) -> Result<ClockZone, D::Error> {
    Ok(match String::deserialize(d)?.as_str() {
        "Local" => ClockZone::Local,
        _ => ClockZone::Slt,
    })
}

impl Default for SystemIsland {
    fn default() -> Self {
        SystemIsland {
            clock: true,
            ping: true,
            fps: true,
            media: true,
            clock_zone: ClockZone::Slt,
            clock_seconds: true,
            clock_format: ClockFormat::Auto,
        }
    }
}

/// The time of the bars' clock: Second Life time (US Pacific) or the
/// computer's own.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ClockZone {
    #[default]
    Slt,
    Local,
}

/// The time zone of the teleport history's days and hours (the Legacy
/// Viewer's FSTPHistoryTZ, SLT by default): UTC, Second Life time (US
/// Pacific) or the computer's own.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum HistoryZone {
    Utc,
    #[default]
    Slt,
    Local,
}

/// A saved history zone: anything unknown falls back to SLT rather than
/// failing the whole file.
fn history_zone_or_slt<'de, D: serde::Deserializer<'de>>(d: D) -> Result<HistoryZone, D::Error> {
    Ok(match String::deserialize(d)?.as_str() {
        "Utc" => HistoryZone::Utc,
        "Local" => HistoryZone::Local,
        _ => HistoryZone::Slt,
    })
}

/// The hours of the bars' clock: as the system's regional format (Windows'
/// short time, LC_TIME elsewhere), 12 hours with AM / PM, or 24 hours.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum ClockFormat {
    #[default]
    Auto,
    H12,
    H24,
}

/// Where the friends' online / offline toasts of Aurora's notification
/// center stand (Preferences › Chat › Toasts), in the room the bars leave
/// (`ui/notification_center/presence.rs`). Top right by default, under the
/// bell, waiting while its cards or its list are out; Firestorm's toasts
/// keep them in their own stack.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum PresencePosition {
    TopLeft,
    TopCenter,
    #[default]
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl PresencePosition {
    pub const ALL: [PresencePosition; 6] = [
        PresencePosition::TopLeft,
        PresencePosition::TopCenter,
        PresencePosition::TopRight,
        PresencePosition::BottomLeft,
        PresencePosition::BottomCenter,
        PresencePosition::BottomRight,
    ];

    /// The toasts start from the top of the room and stack downwards, or
    /// from its bottom and stack upwards.
    pub fn top(self) -> bool {
        matches!(self, Self::TopLeft | Self::TopCenter | Self::TopRight)
    }

    /// The name of the place in the preferences.
    pub fn label(self) -> &'static str {
        match self {
            Self::TopLeft => aurora_i18n::tr!("ui-options-position-top-left"),
            Self::TopCenter => aurora_i18n::tr!("ui-options-position-top-center"),
            Self::TopRight => aurora_i18n::tr!("ui-options-position-top-right"),
            Self::BottomLeft => aurora_i18n::tr!("ui-options-position-bottom-left"),
            Self::BottomCenter => aurora_i18n::tr!("ui-options-position-bottom-center"),
            Self::BottomRight => aurora_i18n::tr!("ui-options-position-bottom-right"),
        }
    }

    /// The word of `AURORA_DEMO_PRESENCE` (`top-left` … `bottom-right`).
    pub fn from_word(word: &str) -> Option<Self> {
        Some(match word {
            "top-left" => Self::TopLeft,
            "top-center" => Self::TopCenter,
            "top-right" => Self::TopRight,
            "bottom-left" => Self::BottomLeft,
            "bottom-center" => Self::BottomCenter,
            "bottom-right" => Self::BottomRight,
            _ => return None,
        })
    }
}

/// The order of the landmarks in Aurora's "Places" (`ui/places/aurora.rs`):
/// last visit first (the default), by name, or newest landmark first.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum PlacesSort {
    #[default]
    Visit,
    Name,
    Created,
}

/// What a plain, Shift or Ctrl left click on another avatar's name plate
/// does (Preferences › Avatars). Each gesture chooses an avatar-menu action
/// independently; Nothing, the default, leaves the click to the world.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum PlateClick {
    #[default]
    Nothing,
    Profile,
    InstantMessage,
    OfferTeleport,
    Menu,
}

impl PlateClick {
    pub const ALL: [PlateClick; 5] = [
        PlateClick::Nothing,
        PlateClick::Profile,
        PlateClick::InstantMessage,
        PlateClick::OfferTeleport,
        PlateClick::Menu,
    ];
}

/// What the crash window does with a crash report (Preferences › Privacy).
/// It becomes a public GitHub issue in the tester's name, hence Ask by
/// default where the Legacy Viewer always sends to its own server
/// (llcrashlogger.cpp, CrashSubmitBehavior).
/// How many asset downloads may be under way at once (`aurora_net::AssetConnections`).
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum DownloadConnections {
    /// Adaptive, or limited when a network adapter known to lose its link
    /// under many connections is present (`net_adapters::needs_limited`).
    #[default]
    Automatic,
    /// Always follow the link (`fetch_pace.rs`), Aurora's fast default.
    Adaptive,
    /// Always the Legacy Viewer's bounded connections.
    Limited,
    /// The user's own number, `Settings::downloads_at_once`, on every grid.
    Custom,
}

/// The look of the world's hover tips (Preferences › Interface): a bubble
/// next to the pointer, a card with the details and the actions (the
/// default), or a fixed readout in a corner.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum HoverTipForm {
    Bubble,
    #[default]
    Card,
    Readout,
}

impl HoverTipForm {
    pub const ALL: [HoverTipForm; 3] = [HoverTipForm::Bubble, HoverTipForm::Card, HoverTipForm::Readout];
}

/// The world's hover tips: what is under the pointer, object, avatar or
/// land (the Legacy Viewer's "Hover Tips" of panel_preferences_UI.xml).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct HoverTips {
    /// ShowHoverTips (View › Show Tips, Ctrl+Shift+T). Off by default, the
    /// human's choice (2026-10-21); the Legacy Viewer's is on.
    pub enabled: bool,
    pub form: HoverTipForm,
    /// Avatar tips even with `enabled` off, objects and land then showing
    /// none (#2475; the Legacy Viewer has no such switch, its avatar tips
    /// follow ShowHoverTips alone). Off, so nothing changes for anyone.
    pub avatars: bool,
    /// ShowAllObjectHoverTip: every object, not only those that can be
    /// touched, paid, bought or have media (off, as in the Legacy Viewer).
    pub all_objects: bool,
    /// ShowLandHoverTip: the parcel under the pointer (off, as in the
    /// Legacy Viewer).
    pub land: bool,
    /// FSShowGroupTitleInTooltip: the avatars' group title above their name.
    pub group_titles: bool,
    /// Seconds the pointer rests before a tip shows (ObjectInspectorTooltipDelay
    /// and AvatarInspectorTooltipDelay, one setting here).
    pub delay: f32,
}

/// The longest hover tip delay of the preferences' slider (the Legacy
/// Viewer's delay sliders go to 6 s).
pub const MAX_HOVER_TIP_DELAY: f32 = 6.0;

impl Default for HoverTips {
    fn default() -> Self {
        HoverTips {
            enabled: false,
            form: HoverTipForm::Card,
            avatars: false,
            all_objects: false,
            land: false,
            group_titles: true,
            delay: 0.35,
        }
    }
}

/// Second Life's main grid, or its beta grid (Aditi).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum GridChoice {
    // (a file saved when other grids could be chosen)
    #[serde(alias = "Custom")]
    SecondLife,
    SecondLifeBeta,
}

impl GridChoice {
    /// The address of the grid's login server.
    pub fn login_uri(self) -> &'static str {
        match self {
            GridChoice::SecondLife => aurora_net::login::SL_MAIN_GRID,
            GridChoice::SecondLifeBeta => aurora_net::login::SL_BETA_GRID,
        }
    }
}

/// Debug views, not saved: they reset at each launch. The rendering types
/// and the transparency are menu entries; the others are for the demo's
/// pictures (AURORA_DEMO_DEBUG).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DebugView {
    /// "Show transparency" (Ctrl+Alt+T,LLDrawPoolAlpha::sShowDebugAlpha).
    pub show_alpha: bool,
    /// ... rigged faces too (Firestorm sShowDebugAlphaRigged).
    pub show_alpha_rigged: bool,
    pub wireframe: bool,
    /// Glow amount view (red = glow x10).
    pub glow_view: bool,
    /// The shadow cascade each pixel reads, instead of the image.
    pub shadow_view: bool,
    /// The ambient occlusion alone, instead of the image.
    pub ao_view: bool,
    /// Magenta where the sort of the local lights by screen tile misses one.
    pub check_light_sets: bool,
    /// Magenta where the sort of the reflection probes misses one.
    pub check_probe_sets: bool,
    /// Advanced › Rendering types: what is not drawn (the Legacy Viewer's
    /// render types, not saved there either).
    pub hidden_types: crate::scene::render_types::Hidden,
}

impl DebugView {
    /// What the renderer is asked for.
    pub fn render(&self) -> aurora_render::DebugRender {
        aurora_render::DebugRender {
            shadows: self.shadow_view,
            ambient_occlusion: self.ao_view,
            check_light_sets: self.check_light_sets,
            check_probe_sets: self.check_probe_sets,
        }
    }
}

/// The conversation log window's view menu (menu_conversation_log_view.xml).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ConversationLogView {
    /// CallLogSortOrder: by date (1, the default) or by name (0).
    pub by_date: bool,
    /// SortFriendsFirst (on).
    pub friends_first: bool,
    /// ShowBlockedConvHistory (off).
    pub show_blocked: bool,
}

impl Default for ConversationLogView {
    fn default() -> Self {
        ConversationLogView {
            by_date: true,
            friends_first: true,
            show_blocked: false,
        }
    }
}

/// The draw distance's range (m): the Legacy Viewer's Graphics slider
/// (RenderFarClip, panel_preferences_graphics1.xml, 32 to 1024). A region
/// sends what it allows of it (OpenSim's MaxDrawDistance, 512 by default).
pub const DRAW_DISTANCE_MIN: f32 = 32.0;
pub const DRAW_DISTANCE_MAX: f32 = 1024.0;
/// The frame rate limit's range (images per second): the slider of
/// Preferences › Graphics, and what the `fps` chat command keeps to. The
/// settings file and `--fps-limit` go up to 500 (`Settings::sanitize`).
pub const FPS_LIMIT_MIN: u32 = 10;
pub const FPS_LIMIT_MAX: u32 = 360;
/// The nearest reach of the automatic reflection probes (`probe_range`).
pub const PROBE_RANGE_MIN: f32 = 32.0;
/// The reflection probes' refresh rate range (captures a second): the slider
/// of Preferences › Graphics (`probe_refresh`). The default is the pace the
/// Second Life viewer draws at 60 fps: one probe face a frame, with no
/// setting.
pub const PROBE_REFRESH_MIN: u32 = 5;
pub const PROBE_REFRESH_MAX: u32 = 60;
pub const PROBE_REFRESH_DEFAULT: u32 = 60;

/// ToastGap's default (settings.xml) and its slider's top
/// (panel_preferences_UI.xml).
pub const TOAST_GAP: f32 = 7.0;
pub const TOAST_GAP_MAX: f32 = 30.0;

/// A gap between toasts as the toasts use it: whole points, 0 to 30, the
/// default for a value that is not a number.
pub fn toast_gap(gap: f32) -> f32 {
    if gap.is_finite() {
        gap.round().clamp(0.0, TOAST_GAP_MAX)
    } else {
        TOAST_GAP
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub area_search: area_search::AreaSearch,
    /// Firestorm Language: default follows the OS.
    pub language: String,
    /// Firestorm LanguageIsPublic, exposed through llGetAgentLanguage.
    pub language_is_public: bool,
    /// The interface uses `custom_language_file` instead of `language`
    /// (an Aurora addition, language_file.rs).
    pub custom_language: bool,
    /// The Fluent catalog file chosen for the interface, "" for none: read
    /// at startup (language_file.rs). A path of this PC.
    pub custom_language_file: String,
    /// The Legacy Viewer's FSBrowserHomePage: the page the built-in web browser (toolbar
    /// button) opens on (Preferences › Network and cache).
    pub browser_home_page: String,
    /// PreferredBrowserBehavior (Preferences › Network and cache).
    pub browser_behavior: BrowserBehavior,
    /// The floating Stand / Stop flying buttons over the world
    /// (Preferences › Layout; on by default, like the Legacy Viewer's
    /// panel). Off: the panel never shows, the menus still stand or land.
    pub show_stand_fly_panel: bool,
    /// ShowHUDAttachments, enabled by default in Firestorm.
    pub show_huds: bool,
    /// sunbeacon / moonbeacon: a line from the avatar towards the sun or
    /// the moon ("Show Beacon" of the Sun & Moon tab).
    pub sun_beacon: bool,
    pub moon_beacon: bool,
    pub beacons: crate::world::beacons::Beacons,
    pub world_overlays: crate::world::beacons::Overlays,
    /// Debug overlays (not saved).
    #[serde(skip)]
    pub debug: DebugView,
    /// DebugSettingsHideDefault: the Debug Settings window lists the changed
    /// settings only.
    pub debug_settings_changed_only: bool,
    /// The "ignore" of the DebugSettingsWarning notification.
    pub debug_settings_warning_ignored: bool,
    /// Local construction preferences and layout, shared by every account.
    pub build: crate::build::BuildSettings,
    /// Camera (Firestorm "Move & View › View").
    pub camera: crate::camera::CameraSettings,
    /// The crosshair in mouselook (ShowCrosshairs; #1166).
    pub crosshair: crate::ui::crosshair::Settings,
    /// Size and appearance of the ordinary mouse pointer.
    pub pointer: crate::cursors::Preferences,
    /// Ground foot geometry after wearing/detaching a body attachment.
    pub auto_hover_height: bool,
    /// Fixed adjustment added to each automatic grounding estimate (metres).
    pub auto_hover_offset: f32,
    /// Seconds our avatar takes to glide between its standing and crouching
    /// heights (Hover Height › Crouching; 0 jumps). Aurora's own.
    pub crouch_hover_glide: f32,
    /// None keeps the former shared hover options until the first login.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) hover_height_accounts: Option<std::collections::HashMap<uuid::Uuid, hover_height::Preferences>>,
    /// Runtime hover options belong to this account after login.
    #[serde(skip)]
    pub(crate) hover_height_account: Option<uuid::Uuid>,
    /// Contacts window (Friends / Groups / Contact sets).
    pub contacts: crate::ui::contacts::ContactsSettings,
    /// Radar of the People window.
    pub radar: crate::ui::people::RadarSettings,
    /// Friends tab of the People window.
    pub friends_list: crate::ui::people::FriendsSettings,
    pub inventory: crate::ui::inventory::InventoryPreferences,
    pub texture_library: crate::ui::texture_library::Preferences,
    pub gestures: crate::ui::gestures::Settings,
    pub imports: crate::imports::Preferences,
    pub ao: crate::ao::Settings,
    /// Requested position lock and options, independent for each avatar.
    pub bridge: std::collections::HashMap<uuid::Uuid, crate::world::bridge::Preferences>,
    /// Show Friends Only and keeping it after a teleport, for each account
    /// (FSRenderFriendsOnly, FSRenderFriendsOnlyPersistsTP: per-account settings).
    pub friends_only: std::collections::HashMap<uuid::Uuid, crate::world::friends_only::Preferences>,
    /// Accounts whose radio was explicitly switched on. Only the intent is
    /// remembered across logins (#2514), never a parcel or manual stream URL.
    pub parcel_music_accounts: std::collections::HashSet<uuid::Uuid>,
    /// Photo window (Firestorm's snapshot floater settings).
    pub snapshot: crate::snapshot::Settings,
    /// Depth of field (Preferences › Graphics).
    pub dof: crate::dof::Settings,
    /// Motion blur (Preferences › Graphics), Aurora's own.
    pub motion_blur: crate::motion_blur::Settings,
    pub shape_show_hints: bool,
    pub shape_height_feet: bool,
    /// AppearanceCameraMovement (llpaneleditwearable.cpp): frame the edited
    /// body part automatically. Independent of the customise animation.
    pub appearance_camera_movement: bool,
    /// The appearance editors stand our avatar up and play the customise
    /// animation, which turns it to face the camera (on, as the Legacy
    /// Viewer always does; Preferences › Avatars › Animations). Off, our
    /// avatar keeps its pose. Camera framing is controlled independently.
    pub customize_animation: bool,
    /// FSPlayDefaultBentoAnimation: a priority 0 Bento pose plays under
    /// every other animation, so hands, mouth, wings and tail fall back to
    /// a natural pose instead of staying stuck where the last animation
    /// left them (off, as in the Legacy Viewer; Preferences › Avatars ›
    /// Animations).
    pub bento_idle: bool,
    pub script_editor: crate::ui::scripts::settings::ScriptSettings,
    pub username: String,
    pub remember_username: bool,
    /// The saved account of the last login, as (login URI, lowercase user
    /// name): the login screen selects it first (UserLoginInfo, written by
    /// FSPanelLogin::onClickConnect and selected by
    /// FSPanelLogin::addUsersToCombo, indra/newview/fspanellogin.cpp).
    /// Browsing the cards changes `username`, never this; it is not saved
    /// when the user name is not remembered.
    pub last_login: Option<(String, String)>,
    /// Remember the password (its login hash, in the system credential
    /// store; Firestorm "Remember password"). Off by default.
    pub remember_password: bool,
    pub grid: GridChoice,
    /// The login servers (`aurora_net::login::unencrypted_server`) the user
    /// agreed to log in to over plain http, asked once each. "Reset
    /// everything" forgets them: the question comes back.
    pub unencrypted_logins: Vec<String>,
    pub start_location: String,
    pub start_region: String,
    pub draw_distance: f32,
    /// FSRenderFarClipStepping: after the login and a teleport to another
    /// region, the draw distance starts at 32 m and doubles every
    /// `draw_distance_stepping_interval` seconds (settings/draw_stepping.rs;
    /// off).
    pub draw_distance_stepping: bool,
    /// FSRenderFarClipSteppingInterval: 20 s, 5 to 30 (Debug Settings only).
    pub draw_distance_stepping_interval: u32,
    /// The steps under way; the file keeps the user's draw distance.
    #[serde(skip)]
    pub draw_stepping: Option<draw_stepping::Stepping>,
    /// Autotune, the Performance window's target frame rate
    /// (settings/autotune.rs; off).
    pub autotune: autotune::Config,
    /// The user's draw distance and avatars in full while Autotune holds the
    /// live ones: never saved, they are what is written in their place.
    #[serde(skip)]
    pub autotune_hold: Option<autotune::Hold>,
    /// The user's values where the test variables of this launch
    /// (`AURORA_*`) hold others (settings/test_hold.rs): never saved, they
    /// are what is written in their place.
    #[serde(skip)]
    pub test_hold: Option<test_hold::TestHold>,
    /// The GPU to draw with (Preferences › Graphics; #894): empty for the
    /// automatic choice (discrete first), or the adapter's name; read at
    /// startup (`aurora_render::adapter_choice`), `AURORA_GPU` overrides it.
    pub gpu_adapter: String,
    /// The graphics driver whose "out of date" warning the user dismissed
    /// on the login screen (`gpu_driver::Notice::key`): a newer driver that
    /// is still too old warns again.
    pub gpu_driver_dismissed: String,
    /// Let other programs' overlay layers (Steam overlay, RivaTuner, Epic…)
    /// into the viewer (Preferences › Graphics); off: kept out at startup
    /// (`aurora_render::vulkan_layers`), read by `allow_overlays_at_start`.
    pub allow_overlays: bool,
    pub vsync: bool,
    /// Direct presentation (Preferences › Graphics › Smoothness; off): with
    /// vsync off, on Windows with an NVIDIA card, the window leaves the
    /// driver's slow path and may tear (aurora-render's present.rs
    /// `VsyncFirst`). `AURORA_DIRECT_PRESENT` forces it for a launch.
    pub direct_present: bool,
    pub shadows: bool,
    /// Local time of day: 0 shared (region EEP), 1 sunrise, 2 noon, 3 sunset, 4 midnight.
    pub time_of_day: u8,
    /// Crossfade (s) of manual environment changes: selector, presets
    /// (Firestorm FSEnvironmentManualTransitionTime, 0 = instant).
    pub env_manual_transition: f32,
    /// Keep the local environment from one session to the next (Firestorm
    /// EnvironmentPersistAcrossLogin, on).
    pub env_persist: bool,
    /// Sky, water and day cycle lists A–Z instead of the inventory's order
    /// (an Aurora switch on the lists, off: the order since #812; the
    /// Legacy Viewer's lists are always by name).
    pub env_lists_by_name: bool,
    /// The waves of enhanced water (the Sea window).
    pub sea: crate::sea::SeaSettings,
    /// Which stars the night sky shows: the real sky over Paris (Aurora's
    /// default) or the Legacy Viewer's random stars (world/night_sky.rs).
    pub night_sky: crate::world::night_sky::NightSky,
    /// Where on Earth the real sky is seen from (Paris by default).
    pub night_sky_place: crate::world::night_sky::SkyPlace,
    /// Its latitude (degrees north): the preset's, or the one typed for
    /// Custom.
    pub night_sky_latitude: f32,
    /// Its longitude (degrees east), the same way; it counts with the real
    /// time only.
    pub night_sky_longitude: f32,
    /// What sets the real sky's hour: the region's sun (default) or the
    /// clock.
    pub night_sky_hour: crate::world::night_sky::StarHour,
    /// Brightness of the real stars, 0.5 to 4 times the catalogue's.
    pub night_sky_gain: f32,
    /// Brightness of the real sky's Milky Way, 0 (hidden) to 2 times its
    /// map's light.
    pub night_sky_milky_way: f32,
    pub exposure: f32,
    /// Contrast adaptive sharpening (Firestorm RenderCASSharpness, 0.4).
    pub sharpen: f32,
    /// Glow of faces with a glow value (Firestorm RenderGlow, on).
    pub glow: bool,
    /// Aurora's bloom around the bright parts of the image (the Legacy
    /// Viewer has none): off by default.
    pub bloom: bool,
    /// The share of the light over the threshold it spreads (0.05 to 1).
    pub bloom_strength: f32,
    /// Planet curvature (aurora_render::curvature, Aurora's own; the
    /// Legacy Viewer draws the regions flat): off by default.
    pub planet_curvature: bool,
    /// The planet's radius (km), the Earth's by default.
    pub planet_radius_km: f32,
    /// GPU occlusion culling: objects hidden behind others are not drawn
    /// (Firestorm UseOcclusion, on by default). Renamed from `gpu_occlusion`
    /// (off while it cost more than it saved) so that saved settings take
    /// the new default.
    pub occlusion_culling: bool,
    pub lod_factor: f32,
    /// A level of detail of a mesh that its creator left nearly empty, or as
    /// heavy as the high level, is replaced by one Aurora generates from the
    /// mesh (scene/meshes.rs, `aurora_assets::mesh_lod`). The Legacy Viewer
    /// draws every level as uploaded. Off by default while it is marked
    /// experimental (the human's request, 2026-12-09; it was on by default
    /// from 2026-11-17 until then).
    pub lod_repair: bool,
    /// A mesh with a dense high level is drawn from a lighter version that
    /// Aurora generates from it while the object does not fill the screen
    /// (`scene::high_band`), and as uploaded up close. The Legacy Viewer has
    /// one high level. On by default (the human's request, 2026-12-22; off
    /// from 2026-12-09 until then), and still marked experimental.
    pub lod_lighten: bool,
    /// With `lod_lighten`, what an avatar wears is drawn as uploaded while
    /// the avatar stands closer than `lod_worn_distance`; off, from its
    /// lighter version at any distance (`Scene::worn_near`). Aurora's own;
    /// on by default (the human's request, 2026-11-17).
    pub lod_worn_original: bool,
    /// That distance, in metres (`scene::WORN_NEAR` by default, within
    /// `scene::WORN_NEAR_BOUNDS`).
    pub lod_worn_distance: f32,
    /// Smooth level-of-detail changes (scene/lod_fade.rs, Aurora's own): a
    /// short dithered cross-fade from an object's old level to its new one,
    /// and a margin before it takes a coarser one. The Second Life viewer,
    /// Firestorm and Alchemy swap at once, with no margin. On by default;
    /// `AURORA_LOD_FADE=0|1` overrides it for a launch.
    pub smooth_lod: bool,
    /// RenderTreeLODFactor: the detail of Linden trees at a distance; 0 draws
    /// no tree nor grass (scene/tree_detail.rs). Preferences › Graphics
    /// "Trees", 0 to 1 (the Legacy slider starts at 0.125); the levels set
    /// 0 (Potato), 0.5 or 1 (Deluxe), as its featuretable.
    pub tree_lod_factor: f32,
    /// Objects fade at the edge of the draw distance instead of popping
    /// (scene/edge_fade.rs, Aurora's own: the Second Life viewer, Firestorm
    /// and Alchemy have no such fade). On by default since version 50 (a
    /// founder's decision, 2026-12-08); no graphics level sets it, as
    /// `smooth_lod`.
    pub object_fade: bool,
    /// Texture memory sized from the detected video memory (else `texture_budget_mb`).
    pub texture_budget_auto: bool,
    pub texture_budget_mb: u32,
    /// The largest side, in pixels, ordinary world textures are loaded at
    /// (the Legacy Viewer's RenderMaxTextureResolution: 512, 1024 or 2048,
    /// 2048 by default): `TextureStreamer::max_resolution`.
    pub max_texture_resolution: u32,
    /// Start new world textures at lower detail during busy arrivals or
    /// fast movement. Aurora's own, independent of the graphics level:
    /// 0 automatic, 1 always, 2 off.
    pub adaptive_texture_loading: u8,
    /// Give scenery textures priority over other avatars and their outfits.
    /// Independent of adaptive texture loading, off by default.
    pub prioritize_world_textures: bool,
    /// Full PBR materials on objects and terrain. Potato keeps base color and alpha
    /// and skips the secondary texture maps to save video memory.
    pub pbr_enabled: bool,
    /// The windows' scale (Preferences › Interface › Windows): egui's zoom,
    /// so everything that is not a bar follows it (windows, dialogs,
    /// notifications, the overlays over the world). Firestorm has a single
    /// UIScaleFactor for the whole interface.
    pub ui_scale: f32,
    /// The bars' scale: the top bar, the toolbars, the dock, the chat bar and
    /// the menus they open, drawn at `bar_scale / ui_scale` of the windows'
    /// zoom (`ui::bar_scale`). Aurora's own: Firestorm scales its toolbars
    /// with the rest. Version 49 gives it the scale a file had.
    pub bar_scale: f32,
    pub particle_filters: crate::world::particle_filters::ParticleFilters,
    /// Windows snap to each other and to the edges while they are moved or
    /// resized (Firestorm SnapEnabled, on).
    pub snap_windows: bool,
    /// Which buttons the windows' title bars show, for every window and for
    /// one kind of window (Preferences › Layout › Window title bars, and the
    /// title bar's right-click menu; `ui::widgets::title_buttons`). Empty:
    /// every button shown, as in Firestorm, whose FSHideHelpButtons (off)
    /// hides the help button alone. The close cross is never hidden.
    pub title_buttons: crate::ui::widgets::title_buttons::TitleButtons,
    /// Performance opens with the session (Preferences › General, off):
    /// the user's choice only, not the window's state at exit. Off, the
    /// frame rate of the bars opens it.
    pub show_perf: bool,
    /// Conversations and the mini-map open with the session: the window's
    /// last open or close, or the switch of Preferences › Layout › Startup
    /// turned since (`ui::StartupWindows`).
    pub show_chat: bool,
    pub show_minimap: bool,
    /// Nearby-chat docking and visibility; geometry stays in ui_layout.ron.
    pub nearby_chat_window: NearbyChatWindow,
    /// LLFloaterCamera / LLFloaterMove save_visibility (their floater XML).
    pub show_camera_controls: bool,
    pub show_movement_controls: bool,
    /// FSUseStandalonePlaceDetailsFloater: landmarks, place links and history
    /// entries open in their own window instead of the Places window.
    pub standalone_place_details: bool,
    /// FSInspectColumnConfig: columns of the Inspect window's Details table (ui/inspect).
    pub inspect_columns: u32,
    /// The same for what an avatar wears.
    pub inspect_avatar_columns: u32,
    /// The 3D views have a light ground.
    pub stage_light: bool,
    /// FSTPHistoryTZ: the time zone of the teleport history's days, chosen
    /// in its menu (`ui/places.rs`).
    #[serde(deserialize_with = "history_zone_or_slt")]
    pub tp_history_zone: HistoryZone,
    /// Ask before a teleport to a landmark, a history entry or a place link
    /// (TeleportFromLandmark, TeleportToHistoryEntry, TeleportViaSLAPP; the
    /// box "Do not show again" of the confirmation turns it off). Firestorm
    /// keeps one "ignore" per notification: one setting here for the three.
    pub confirm_teleports: bool,
    /// SettingsMakeNoTrans is asked (its "ignore" box turns it off; shown
    /// by default like the notification).
    pub confirm_no_transfer_settings: bool,
    /// ChangeObjectBonusFactor is asked before Region / Estate sends a new
    /// object bonus (its "ignore" box turns it off; shown by default).
    pub confirm_object_bonus: bool,
    /// The object menu asks before "Return" (ReturnToOwner), "Drop"
    /// (AttachmentDrop) and the script actions on a selection
    /// (ConfirmScriptModify); their "ignore" boxes turn these off.
    pub confirm_return_to_owner: bool,
    pub confirm_attachment_drop: bool,
    pub confirm_script_modify: bool,
    /// ConfirmCloseAll when an open IM has an active voice call.
    pub confirm_close_all_ims: bool,
    /// The Marketplace listings ask before a move from the inventory
    /// (ConfirmMerchantMoveInventory), a change to an active listing
    /// (ConfirmMerchantActiveChange), a version folder leaving its place
    /// (ConfirmMerchantClearVersion), a listing folder moved or deleted
    /// (ConfirmListingCutOrDelete) and an unlist (ConfirmMerchantUnlist);
    /// their "ignore" boxes turn these off. All on by default.
    pub confirm_merchant_move: bool,
    pub confirm_merchant_active_change: bool,
    pub confirm_merchant_clear_version: bool,
    pub confirm_merchant_listing_delete: bool,
    pub confirm_merchant_unlist: bool,
    /// RegionCheckTextureHeights: Region / Estate asks before sending
    /// elevation ranges whose low end is above the high one ("Don't ask"
    /// turns it off; on by default).
    pub region_check_texture_heights: bool,
    /// Ask before a payment above `payment_confirm_threshold` L$
    /// (FSConfirmPayments, on by default).
    pub confirm_payments: bool,
    /// FSPaymentConfirmationThreshold: 200 L$ by default.
    pub payment_confirm_threshold: i32,
    /// Preferences › Chat › Conversations: whose direct payment to us opens
    /// their conversation on its card (#1198, #2638); otherwise it shows
    /// there only when it is open. Friends by default.
    pub payment_received_opens: crate::world::payments::Opens,
    /// Preferences › Chat › Conversations: whose conversation our own direct
    /// payment opens on its card (#1198, #2638); otherwise it shows there
    /// only when it is open. Never by default.
    pub payment_sent_opens: crate::world::payments::Opens,
    /// Preferences › Chat › Notifications: sales, objects paid, a group's
    /// money and other L$ that are not a resident's direct payment show a
    /// toast (#2675). Off by default, where the Legacy Viewer's
    /// NotifyMoneyChange and NotifyMoneyReceived are on: the row under the
    /// balance says it without covering the world, and a busy seller would
    /// get one toast per sale.
    pub notify_money_received: bool,
    /// Preferences › Chat › Notifications: a resident's direct payment with
    /// no card shows a toast (NotifyMoneyChange and NotifyMoneyReceived, on
    /// by default, #2675).
    pub notify_direct_payment: bool,
    /// A direct payment's toast only above `notify_direct_threshold` L$.
    pub notify_direct_above: bool,
    pub notify_direct_threshold: i32,
    /// A sale's toast only above `notify_money_threshold` L$.
    pub notify_money_above: bool,
    pub notify_money_threshold: i32,
    /// Preferences › Layout › Bars and the balance's right click: L$
    /// received (or bought) show under the balance, in green, before they
    /// join it (`ui/balance_gains.rs`, Aurora's own, on by default).
    pub balance_shows_received: bool,
    /// The same for L$ spent, in red.
    pub balance_shows_spent: bool,
    /// Mini-map and world map options (Firestorm MiniMap* / Map* settings).
    pub maps: MapSettings,
    /// "Search": last tab, rating boxes and land limits.
    pub search: crate::world::search::SearchSettings,
    /// Other panels open at exit (restored at startup) and the People tab.
    pub show_people: bool,
    pub people_tab: u8,
    pub show_inventory: bool,
    pub show_appearance: bool,
    /// Crop outfit gallery previews to fill their frames (off: fit the whole image).
    pub appearance_fill_previews: bool,
    /// The order of the Favorite Wearables list (FSWearableFavoritesSortOrder).
    pub wearable_favorites_sort: crate::world::wearable_favorites::SortOrder,
    /// The Favorite Wearables' custom orders (`SortOrder::Custom`), per
    /// account: for each view, its originals in the order dragged.
    pub wearable_favorites_order: std::collections::HashMap<uuid::Uuid, crate::world::wearable_favorites::Orders>,
    /// The Appearance tab shown at exit (gallery, outfit list, worn), shown
    /// again at the next start, as the Legacy Viewer's `LastAppearanceTab`.
    pub appearance_tab: u8,
    /// The order of the Appearance outfits (FSOutfitListSortOrder and
    /// OutfitGallerySortOrder, saved like them).
    pub appearance_outfit_sort: crate::world::outfit_folders::Sort,
    pub show_ao: bool,
    /// Loading / teleport screens show the last view, blurred.
    pub loading_backdrop: bool,
    pub mouse_sensitivity: f32,
    pub window_width: u32,
    pub window_height: u32,
    /// Last window position (outer, physical pixels) and maximized state
    /// (Firestorm WindowX / WindowY / WindowMaximized). A first launch opens
    /// maximized (`window_starts_maximized`).
    pub window_x: Option<i32>,
    pub window_y: Option<i32>,
    pub window_maximized: bool,
    /// Last monitor identity/geometry for restoring this PC's main window.
    pub window_display: Option<crate::window_display::SavedDisplay>,
    /// Bring the viewer's window back when displays change.
    pub window_display_recovery: bool,
    /// Start in a borderless window covering the current monitor.
    pub window_fullscreen: bool,
    /// Legacy single-account authorization, read once for migration only,
    /// and written back to the file alone until the credential store has
    /// taken it (`file_value`).
    #[serde(skip_serializing)]
    pub mfa_hash: String,
    /// The account (login URI, user name in lower case) `mfa_hash` belongs
    /// to: the one the file named when it was read without this field
    /// (`finished`), kept through account switches so that it goes to that
    /// account's store entry only (`legacy_mfa_for`).
    #[serde(default, skip_serializing)]
    pub mfa_hash_for: Option<(String, String)>,
    pub font: String,
    pub font_scale: f32,
    /// Text size of the conversations, independent of `font_scale`
    /// (ChatFontSize, Preferences › Chat; 1.0 is the Legacy Viewer's Medium):
    /// their messages, names and times, the chat lines over the world and
    /// the chat fields. A multiplier in the limits of the interface's text
    /// size rather than the Legacy Viewer's four steps.
    pub chat_font_scale: f32,
    /// The times of the nearby chat's lines and of its cards over the world
    /// (FSShowTimestampsNearbyChat, on; Preferences › Chat › Nearby chat).
    pub chat_timestamps_nearby: bool,
    /// The times of the conversations' lines, private and group
    /// (FSShowTimestampsIM, on; Preferences › Chat › Conversations).
    pub chat_timestamps_im: bool,
    /// The channel selector of the nearby chat's field (FSShowChatChannel,
    /// off by default; Preferences > Chat). "/n" before the text works
    /// without it.
    pub show_chat_channel: bool,
    /// The emojis used last as a row above the chat fields (Preferences >
    /// Chat; off, the human's choice of 2026-11-10; no room before a first
    /// emoji is sent).
    pub show_recent_emojis: bool,
    /// What shows and hides that row from the chat bar and both
    /// Conversations composers: a right click on their emoji button (the
    /// default), their arrow, or neither (Preferences > Chat, both chat
    /// styles; `RecentEmojisToggle`).
    pub recent_emojis_toggle: RecentEmojisToggle,
    /// Our own objects' script errors in the nearby chat, with a red
    /// warning sign, instead of opening the Script debug window, which
    /// still keeps them (ShowScriptErrorsLocation 0; on, the human's choice
    /// for #1263, the window in the Legacy Viewer; Preferences > Chat).
    pub script_errors_in_chat: bool,
    /// They are also said on `script_errors_channel` (off; #1263, not in
    /// the Legacy Viewer).
    pub script_errors_to_channel: bool,
    pub script_errors_channel: i32,
    /// What objects say in the nearby chat on one small row like the
    /// viewer's notices (#475, off by default; Preferences > Chat). Not in
    /// the Legacy Viewer.
    pub compact_automated_chat: bool,
    /// An emote ("/me waves") joins its sender's group under one header in
    /// the Aurora style, instead of standing alone (off by default;
    /// Preferences > Chat). An Aurora option; the Legacy Viewer always groups
    /// emotes.
    pub group_emotes: bool,
    /// The username beside the sender's display name on the message lines
    /// of the nearby chat and every conversation, in every chat style
    /// (Preferences › Chat), and in the other names chat paints
    /// (`World::chat_name`). Off, they show the display name alone;
    /// the name tags and a conversation's top bar keep it, as Avatars ›
    /// Names says. An Aurora option, off by default (the human's decision of
    /// 2026-12-03: shorter headers): Firestorm has no such switch, its chat
    /// header follows the name tags' NameTagShowUsernames alone, on by
    /// default (FSChatHistoryHeader, fschathistory.cpp). A settings file
    /// without the key takes the default, so an update hides them too.
    pub chat_show_usernames: bool,
    /// With it, the system lines of the conversations (calls, automatic
    /// replies) too (off, the human's choice of 2026-10-24).
    pub compact_im_system_lines: bool,
    /// What the nearby chat shows of a blocked resident's lines
    /// (FSShowMutedChatHistory, off: hidden; Preferences › Chat).
    pub blocked_chat: BlockedChat,
    /// An object with an empty name speaks in the nearby chat as "(no
    /// name)", so that its line cannot pass for a resident's (FSMarkObjects,
    /// off; Preferences > Chat).
    pub mark_unnamed_objects: bool,
    /// The local chat bar keeps the keyboard after a message is sent, and
    /// an empty Enter leaves it there (the Legacy Viewer's CloseChatOnReturn
    /// off, FSNearbyChatControl::autohide). On by default (human choice of
    /// 2026-10-16, empty Enter kept since #3349). Off, sending lets the
    /// keyboard go and the next Enter takes the bar back.
    pub chat_keep_focus: bool,
    /// Aurora extension, Enter toggles typing: Enter on an empty field gives
    /// the keyboard back to the world in every conversation too (IMs and
    /// group chats), not only in the nearby chat. Off by default.
    pub chat_enter_toggles: bool,
    /// Aurora extension, Enter returns to the last chat field used: from the
    /// world, Enter focuses the conversation last talked in when its window
    /// is open, instead of always the chat bar. Off by default.
    pub chat_enter_last_field: bool,
    /// The nearby chat fields complete a gesture's trigger after `/`, with
    /// the list of the matching ones (FSChatbarGestureAutoCompleteEnable, on).
    pub chat_gesture_autocomplete: bool,
    /// The nearby chat fields complete the name of a resident around after
    /// three letters (FSChatbarNamePrediction; on, the human's choice of
    /// 2026-10-26, where the Legacy Viewer leaves it off).
    pub chat_name_prediction: bool,
    /// ":" at the start of a line is "/me", in the nearby chat and the
    /// conversations (AllowMUpose, off; #1202): ":waves" is "Name waves".
    pub colon_emote: bool,
    /// A line that opens "((" (or "[[") without closing it gets its "))" on
    /// sending, in the nearby chat and the conversations (AutoCloseOOC, off).
    pub auto_close_ooc: bool,
    /// `@` in a chat field lists the residents of the conversation to mention
    /// (FSUseChatMentionAutoComplete, on).
    pub chat_mention_autocomplete: bool,
    /// When the local chat bar (the chat island) shows: always, only while
    /// it is used (#1009), or never, the Conversations window's Nearby tab
    /// taking Enter (#2696). With the islands, the default dock keeps the
    /// Conversations button while the bar hides.
    pub chat_bar: ChatBar,
    /// Show Contacts in Conversations (Preferences > Chat, on by default as
    /// the Legacy Viewer's always-present entry; it can be hidden there).
    pub show_contacts_tab: bool,
    /// The conversations asked for (a name's menu, a toast, the bell, a
    /// call) open in their own window instead of the Conversations window,
    /// the nearby chat excepted (#717; the Legacy Viewer's separate IM
    /// windows, FSChatWindow 0; off, its tabbed window by default).
    pub conversations_own_windows: bool,
    /// Tell the resident of a conversation that we are typing
    /// (FSSendTypingState, on by default; Preferences > Chat).
    pub send_typing_state: bool,
    /// Our avatar plays the typing animation while we type in the nearby
    /// chat (PlayTypingAnim, on; Preferences > Chat); the typing notices go
    /// out either way.
    pub play_typing_anim: bool,
    /// Our avatar plays the talk, shout or whisper animation when we say a
    /// line aloud in the nearby chat (PlayChatAnim, on; Preferences >
    /// Avatars, beside the typing animation).
    pub play_chat_anim: bool,
    /// An emote ("/me") shows us typing too (FSTypeDuringEmote, off).
    pub type_during_emote: bool,
    /// The name tags show who types: the plates' dots, "(Typing)" on the
    /// classic tags (FSShowTypingStateInNameTag). On, unlike the Legacy
    /// Viewer's off: the plates have shown it since their redesign.
    pub typing_in_name_tags: bool,
    /// A "> " before "… is typing" in the tab of a conversation with one
    /// resident (FSTypingChevronPrefix, off).
    pub typing_chevron: bool,
    /// Opacity of the name tags' background (ChatBubbleOpacity, 0.5).
    pub chat_bubble_opacity: f32,
    /// The objects' floating texts (llSetText) fade from this far from the
    /// camera (FSHudTextFadeDistance, 8 m) over this range
    /// (FSHudTextFadeRange, 4 m).
    pub floating_text_fade_distance: f32,
    pub floating_text_fade_range: f32,
    /// A black or white background behind them (FSHudTextShowBackground,
    /// off), this opaque (FSHudTextBackgroundOpacity, 0.75).
    pub floating_text_background: FloatingTextBackground,
    pub floating_text_background_opacity: f32,
    /// The hovered object's text in front of everything, opaque and unfaded
    /// (FSHudTextUseHoverHighlight, off).
    pub floating_text_hover_highlight: bool,
    /// Opacity of the background of the window with the focus
    /// (ActiveFloaterTransparency, 1), `ui::surface_opacity`.
    pub window_opacity_active: f32,
    /// Opacity of the background of the other windows
    /// (InactiveFloaterTransparency; 1 here where the Legacy Viewer has 0.95:
    /// Aurora's windows are glass already).
    pub window_opacity_inactive: f32,
    /// Opacity of the Conversations window and the detached conversations
    /// while not focused (FSIMOpacity, 1; there the lower of it and the
    /// inactive windows').
    pub conversations_opacity: f32,
    /// Conversations takes the active window's opacity while it has the
    /// focus (FSImActiveOpacityOverride, off).
    pub conversations_active_opacity_override: bool,
    /// Opacity of the background of the bars (Aurora's own, 1).
    pub bar_opacity: f32,
    /// Opacity of the menus' background (FSMenuBackgroundAlpha, 1).
    pub menu_opacity: f32,
    /// Opacity of the chat cards over the world (ConsoleBackgroundOpacity;
    /// 0.75 here where the Legacy Viewer has 0.5: Aurora's cards always had it).
    pub console_opacity: f32,
    /// Opacity of the mini-map's background (FSMiniMapOpacity, 0.66).
    pub minimap_opacity: f32,
    /// The entry of a conversation that receives a message while another
    /// is shown flashes in violet, then stays tinted until read
    /// (FSFloaterIMContainer::startFlashingTab, FlashCount / FlashPeriod;
    /// Preferences > Chat, on).
    pub flash_unread_conversations: bool,
    /// How the Conversations list marks an unread conversation: a tick at
    /// its left edge, a grey pulse behind it or a grey glow round its
    /// picture (Tick).
    pub conversation_unread_mark: UnreadMark,
    /// The button back to the latest messages over a conversation scrolled
    /// away from its end (`ui/chat/latest.rs`, #558; on). The Legacy Viewer
    /// has no such button.
    pub chat_latest_button: bool,
    /// The Conversations button flashes when an IM, a group chat or a
    /// conference message arrives while the window is closed, then stays
    /// lit until it is opened; minimized, its bar flashes instead
    /// (FSNotifyIMFlash, on).
    pub flash_conversations_button: bool,
    /// A resident's line of nearby chat flashes it too, while the window is
    /// closed (FSNotifyNearbyChatFlash, on); the button's right-click menu
    /// turns it off, IMs and group chats keep flashing.
    pub flash_conversations_nearby: bool,
    /// A resident starting to type an IM to us, with no conversation open
    /// yet, opens it with "Incoming message from <name>"
    /// (FSAnnounceIncomingIM, off).
    pub announce_incoming_im: bool,
    /// "(<unread>) " before the window title while IMs, group chats or
    /// conferences wait unread (FSShowMessageCountInWindowTitle, off).
    pub unread_ims_in_window_title: bool,
    /// The thumbnails of the open conversations, with their unread count
    /// (the Legacy Viewer's IM chiclets, #1134): where, or none.
    pub chat_thumbnails: ChatThumbnails,
    /// A thumbnail flashes when its conversation receives a message, then
    /// keeps a mark until it is read (on).
    pub chat_thumbnails_flash: bool,
    /// Arrows scroll the thumbnails that do not fit, beside the chat bar
    /// and at the top right, and beside the chat bar they keep to the gap
    /// before a screen-centred dock, so that it stays put (#3552); off, a
    /// "+N" slot lists them, they take the room they need and the dock
    /// moves right.
    pub chat_thumbnails_scroll: bool,
    /// Flash the taskbar button when a message, an offer or a mention
    /// arrives while the window is not in front (FSFlashOnMessage; on here,
    /// off in the Legacy Viewer: the point of #680 is not to miss them).
    pub flash_on_message: bool,
    /// Also for an object's message (FSFlashOnObjectIM, on).
    pub flash_on_object_im: bool,
    /// Flash for a script dialog (FSFlashOnScriptDialog, off).
    pub flash_on_script_dialog: bool,
    /// How many script dialogs an object keeps open (ScriptDialogLimitations,
    /// one per channel; `world/script_dialog_limit.rs`).
    pub script_dialog_limit: crate::world::script_dialog_limit::Limit,
    /// Windows notifications for messages, mentions, offers and alerts
    /// while the window is not in front (FSEnableGrowl, off).
    pub system_notifications: bool,
    /// The same notifications while the window is in front (FSGrowlWhenActive, off).
    pub system_notifications_when_active: bool,
    pub chat_toast_seconds: f32,
    /// Wrapped text rows above the chat bar (ConsoleMaxLines, 40; 0 hides them).
    pub chat_console_max_lines: u32,
    /// Which way those rows stand from the chat bar they follow.
    pub chat_lines_direction: ChatLinesDirection,
    /// Toast when a friend comes online or goes offline (ChatOnlineNotification, on).
    pub toast_friends_online: bool,
    /// The same notices as a line of nearby chat (OnlineOfflinetoNearbyChat;
    /// off here, on in the Legacy Viewer's own settings).
    pub friends_online_in_chat: bool,
    /// Where those toasts stand with Aurora's notification center.
    pub presence_position: PresencePosition,
    /// A friendship offer shows as a card in the middle of the screen
    /// instead of a toast (`ui::friend_prompt`, #465; on, an Aurora
    /// addition the Legacy Viewer does not have: its toast stays one switch
    /// away).
    pub friend_request_prompt: bool,
    /// A message to the whole region shows as a card in the middle of the
    /// screen instead of a toast (`ui::region_message_prompt`, #1404; on,
    /// an Aurora addition: off gives back the Legacy Viewer's GodMessage
    /// toast). Its line of nearby chat stays either way.
    pub region_message_prompt: bool,
    /// Toast of an IM or conference message out of sight (EnableIMChatPopups, on).
    pub toast_im: bool,
    /// Toast of a group chat message (EnableGroupChatPopups, off).
    pub toast_group_im: bool,
    /// The message toasts also stay under the bell until their conversation
    /// is read. Off: the toast only, as the Legacy Viewer's notification
    /// well never lists IMs (#752).
    pub ims_in_notification_center: bool,
    /// Seconds a message toast stays (NotificationToastLifeTime, 30).
    pub im_toast_seconds: f32,
    /// Points between two stacked toasts, in both notification styles
    /// (ToastGap, 7, its slider 0–30; LLScreenChannel::redrawToasts).
    pub toast_gap: f32,
    /// Width of Aurora's notification center (px, 0 = its default: the
    /// width of the system and bell islands, or 360 under the Legacy
    /// bars), dragged on its left edge (`ui::notification_center`).
    pub notification_width: f32,
    /// Write instant messages, group chats and conferences to text files in
    /// the account's folder (Firestorm KeepConversationLogTranscripts = 2).
    pub log_im: bool,
    /// Write the nearby chat too (Firestorm LogNearbyChat, off).
    pub log_nearby: bool,
    /// Keep the conversation log: who we had an instant message, group chat
    /// or conference with, and when (the Legacy Viewer's
    /// KeepConversationLogTranscripts > 0, on). Independent of `log_im`
    /// here; see `ui/conversation_log.rs`.
    pub log_conversations: bool,
    /// The conversation log window's order and filters.
    pub conversation_log: ConversationLogView,
    /// Reopen the private conversations of the last session at login (the
    /// Legacy Viewer's FSRestoreOpenIMs, off).
    pub reopen_ims: bool,
    /// Show the end of a conversation's file when it opens (LogShowHistory).
    pub log_show_history: bool,
    /// The Chat Service's history of the private conversations, fetched
    /// from the region and shown with the transcripts (the LL viewer's
    /// ChatServiceEnabled, on). Read at login only.
    pub chat_service_history: bool,
    /// Date in the names of these files (LogFileNamewithDate, off).
    pub log_dated_names: bool,
    /// Import the Legacy Viewer's transcripts at each login. On by default
    /// (an Aurora addition): moving between the two viewers keeps the
    /// history, and a notice says what came in.
    pub log_import_at_login: bool,
    /// The user said yes to sharing the Legacy Viewer's folder chosen as the
    /// transcripts' folder: the account's files are then in its own layout
    /// (`<folder>/<first_last>`), so that both viewers read and add to the
    /// same history (an Aurora addition, off until asked and answered when
    /// such a folder is picked). Per account, like the folder
    /// (`settings/chat_log.rs`).
    pub log_legacy_layout: bool,
    /// Ask before opening a web link outside the trusted domains (the box
    /// "Do not warn me again" of the warning turns it off).
    pub warn_external_links: bool,
    /// Sites added to, or removed from, the built-in trusted domains
    /// (Preferences › Protections; link_trust.rs).
    pub trusted_sites: crate::link_trust::TrustedSites,
    /// FSMuteAllGroups: refuse every group chat.
    pub mute_all_groups: bool,
    /// FSMuteGroupWhenNoticesDisabled: refuse group chat of groups whose
    /// notices are turned off.
    pub mute_groups_without_notices: bool,
    /// FSGroupNoticesToIMLog: a group notice also writes a line in its
    /// group's chat, or only its transcript when no chat is open (on).
    pub group_notices_in_chat: bool,
    /// FSBetterGroupNoticesToIMLog: that line starts with "Group Notice Sent
    /// by" and the subject, else it is only the notice's text (on).
    pub group_notice_subjects_in_chat: bool,
    /// GroupSnoozeTime: how long the snooze of a group chat lasts, in
    /// minutes (15; 0 only closes it until its next message). The Legacy
    /// Viewer counts seconds: a snooze is minutes to hours long (#945).
    pub group_snooze_minutes: u32,
    /// FSEnablePerGroupSnoozeDuration: ask the duration at each snooze
    /// (off).
    pub group_snooze_ask: bool,
    /// FSReportBlockToNearbyChat: say in nearby chat when the block list changes.
    pub report_blocks: bool,
    /// MuteListLimit: how many entries the block list takes before it
    /// refuses a new one (1000, as in the Second Life viewer, Firestorm and
    /// Alchemy). Debug Settings only, like theirs; kept within 1000..=5000
    /// (`world::mutes::clamp_limit`, #6780).
    pub mute_list_limit: usize,
    /// Show the invitations to a group we are already in (the Legacy
    /// Viewer's FSShowJoinedGroupInvitations, off: they are dropped).
    pub show_joined_group_invitations: bool,
    /// Tell in nearby chat when the region's script count changes by at
    /// least the threshold (FSReportTotalScriptCountChanges, off; 100).
    pub script_count_alert: bool,
    pub script_count_threshold: u32,
    /// A notice when the region runs another simulator version than the
    /// last one (FSShowServerVersionChangeNotice). Off, unlike the Legacy
    /// Viewer's on: it came at nearly every teleport and region crossing
    /// and told the user nothing they could act on (human choice,
    /// 2026-10-30).
    pub sim_version_alert: bool,
    /// FSDisableReturnObjectNotification: the grid's message that an object
    /// of ours was returned to our inventory is not shown (off, as in the
    /// Legacy Viewer).
    pub hide_object_returns: bool,
    /// Object messages from elsewhere dropped (Preferences › Privacy, #623).
    pub object_im_filter: crate::world::object_im_filter::Settings,
    /// The Omnifilter on or off and its rule set in use (OmnifilterEnabled,
    /// OmnifilterRuleSetID); the rules are in `omnifilter.xml`.
    pub omnifilter: crate::omnifilter::Settings,
    pub anti_spam: crate::world::anti_spam::Settings,
    /// RLVa's options; it is always on, and session restrictions are never
    /// persisted.
    pub rlva: crate::world::rlva::preferences::Preferences,
    /// The pose stand's lock and last pose (FSPoseStandLock,
    /// FSPoseStandLastSelectedPose).
    pub pose_stand: crate::pose_stand::Settings,
    /// Automatic responses and the kept online status modes. While an
    /// account is logged in, its own values (autoresponse_account.rs).
    pub autoresponse: crate::world::status::AutoResponse,
    /// The values of `autoresponse` before per-account responses were given
    /// to an account's first login (#5024): the next ones take the texts only.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) autoresponse_imported: bool,
    /// The account whose responses `autoresponse` holds, and its file.
    #[serde(skip)]
    pub(crate) autoresponse_account: Option<autoresponse_account::Binding>,
    /// The account whose bars and selected interface `toolbar` and
    /// `toolbar_selection` hold, and its file
    /// (interface_account.rs).
    #[serde(skip)]
    pub(crate) interface_account: Option<interface_account::Binding>,
    /// Keyword alerts in chat and IMs (FSKeyword*, Preferences › Chat).
    pub keywords: crate::keywords::KeywordSettings,
    /// Spell checking of the text fields (SpellCheck, SpellCheckDictionary;
    /// Preferences › Chat › Spelling).
    pub spelling: crate::spelling::SpellSettings,
    /// AutoReplace: the keywords of the replacement lists replaced as they
    /// are typed (off, as in the Legacy Viewer).
    pub auto_replace: bool,
    pub name_tag_distance: f32,
    pub show_own_name_tag: bool,
    pub show_friend_name_tags: bool,
    pub show_other_name_tags: bool,
    /// LLVOAvatar::idleUpdateNameTag: fade after a continuous visible interval.
    pub temporary_name_tags: bool,
    pub name_tag_show_seconds: f32,
    /// Complete name plates for friends only: the others stop at the
    /// compact pill (off by default).
    pub plates_friends_only_full: bool,
    /// A friend's name plate takes a light tint of the friends' color of
    /// Preferences › Colors (on by default): friends stand out in a crowd.
    pub plates_friend_tint: bool,
    /// A name plate under the pointer shows full while it stays there (on
    /// by default).
    pub plates_hover_expand: bool,
    pub plate_click: PlateClick,
    pub plate_shift_click: PlateClick,
    pub plate_ctrl_click: PlateClick,
    /// A friend's rights on the Info card of the Aurora profile (on by
    /// default); off, they stay in the Contacts window.
    pub profile_rights: bool,
    /// The place island stretches to the islands on its right (on by
    /// default); off, it is as wide as its content.
    pub place_bar_stretch: bool,
    /// The parcel rights of the place island are named next to their icons
    /// when there is room (off by default: icons alone, named in their
    /// tooltips).
    pub place_bar_rights_text: bool,
    /// Where the islands show the favourites.
    pub favorites_access: FavoritesAccess,
    /// The row of favourites (`FavoritesAccess::Row`) folded to its tab.
    pub favorites_row_folded: bool,
    /// What the system island shows.
    pub system_island: SystemIsland,
    /// Normal-mode visibility, applied before the individual avatar tag preferences.
    pub show_name_tags: bool,
    /// The avatars' name tags in immersive mode (#859): off by default, its
    /// button beside the one that leaves it.
    pub immersive_name_tags: bool,
    /// The HUDs in immersive mode (#1190): shown by default, as Show HUDs
    /// leaves them, its button beside the name tags'.
    pub immersive_huds: bool,
    /// Firestorm's traffic indicator (ShowNetStats, off by default): a
    /// small curve of the network in the system island.
    pub show_net_stats: bool,
    /// The L$ balance in the top bar (the Legacy Viewer's
    /// FSShowCurrencyBalanceInStatusbar, on by default; #1340): hidden, it
    /// stays out of sight on a stream.
    pub show_balance: bool,
    /// The world's hover tips (Preferences › Interface).
    pub hover_tips: HoverTips,
    /// Preferences › Avatars › Animations: follow the first known signal's
    /// elapsed time, including late loading and edit release. Off by default:
    /// the Legacy Viewer starts at asset activation and suspends during edits.
    pub synchronize_animations: bool,
    /// Preferences › Privacy › Scripts and content: make, wear and use the Aurora bridge
    /// (`world/bridge.rs`). On by default, as the Legacy Viewer's UseLSLBridge.
    pub use_bridge: bool,
    /// Experimental filing of new deliveries by the sender's legacy name.
    pub sort_received_items: bool,
    pub received_items_since: i64,
    /// Preferences › Inventory › Received items: a notification for each
    /// Marketplace delivery (Aurora only, the Legacy Viewer just marks the
    /// inbox new; #752). On by default: nothing else tells about a gift.
    pub notify_deliveries: bool,
    /// AutoAcceptNewInventory: accept new resident/object inventory offers
    /// without a prompt. Off by default; give-to-RLVa offers still ask.
    pub auto_accept_inventory: bool,
    /// FSLogAutoAcceptInventoryToChat / FSShowAutoAcceptInventoryInNotifications:
    /// independent receipt feedback, both on by default as in the Legacy Viewer.
    pub auto_accept_inventory_chat: bool,
    pub auto_accept_inventory_notify: bool,
    /// Preferences › Inventory › Received items: keeping an offer opens the
    /// inventory on what it gave (ShowInInventory, off by default as in the
    /// Legacy Viewer).
    pub show_accepted_in_inventory: bool,
    /// The region restart alert (Preferences › Interface › Region restart).
    pub region_restart: crate::world::region_restart::Settings,
    /// "Reduce animations": the interface's pulses, shakes and spinners
    /// stand still (the region restart alert, the rez effect, the bounce of
    /// a hovered name plate), and egui's transitions end at once
    /// (`theme::apply_motion`).
    pub reduce_motion: bool,
    /// Preferences › Accessibility › Previews: the camera's buttons (turn,
    /// higher, lower, nearer, further) under the 3D previews (Inspect,
    /// Area Search, the AO window, the import window), for those who cannot
    /// drag; off, the pointer and the keys turn them (human request,
    /// 2026-12-21). `ui::object_stage::set_camera_buttons`.
    pub preview_camera_buttons: bool,
    /// Preferences › Accessibility › Colour blindness: the interface's
    /// colours adapted to a colour vision deficiency (`crate::colorblind`),
    /// off by default.
    pub color_blindness: crate::colorblind::Deficiency,
    /// How strongly (0–1, 1 by default: the full correction).
    pub color_blindness_strength: f32,
    /// Preferences › Accessibility › Vision: the high contrast palette
    /// (`crate::high_contrast`, #906) instead of the skin's colours, off by
    /// default.
    pub high_contrast: bool,
    /// Preferences › Accessibility › Vision: skip the glass of windows,
    /// bars, menus and dialogs (`crate::disable_glass`), off by default.
    /// Surfaces stay opaque, without frosting the world. High contrast
    /// already does this.
    pub disable_glass: bool,
    /// Preferences › Accessibility › Scrolling: the width, look and
    /// behaviour of every scroll bar (`crate::scroll_bars`).
    pub scroll_bars: crate::scroll_bars::ScrollBars,
    /// Preferences › Appearance › Skin: the accent, background, text and
    /// teal of the interface (`crate::interface_colors`), each the skin's
    /// by default.
    pub interface_colors: crate::interface_colors::InterfaceColors,
    /// The Controls window opens compact on the camera: its joysticks, zoom
    /// and roll (the title button's compact / full, kept: #3904).
    pub compact_controls: bool,
    /// The Controls window's Movement tab opens compact: the movement
    /// buttons and walk / run / fly (its title button, kept: #3904).
    pub compact_movement_controls: bool,
    /// Camera presets, saved from the Controls window (Firestorm's camera
    /// presets, `camera::presets`); kept apart from
    /// `camera`, which "Reset" sets back.
    pub camera_shots: Vec<crate::camera::CameraShot>,
    /// The user's own Rear, Front, Side and Shoulder views (`camera::SavedViews`,
    /// issue #2755), kept by "Reset" like `camera_shots`.
    pub camera_views: crate::camera::SavedViews,
    /// The look of the Conversations window.
    pub chat_style: ChatStyle,
    /// The column of the conversations' workspace stays a rail at any
    /// window width (its button; off, the column follows the window).
    pub chat_column_collapsed: bool,
    /// Pictures and videos under the links of the Conversations window
    /// (Preferences › Chat; `link_preview.rs`).
    pub link_previews: crate::link_preview::Settings,
    /// The Legacy Viewer's conversation options of Preferences › Chat: tab
    /// order and names, moderators, "(You)", brackets, history fade, opening
    /// on offline messages (`ui/chat/conversation_options.rs`).
    pub conversation_options: crate::ui::chat::conversation_options::Settings,
    /// The user's graphics values while the photo window's "Photo quality"
    /// raises them (`snapshot::quality`): never saved, they are what is
    /// written in their place.
    #[serde(skip)]
    pub photo_held: Option<crate::snapshot::quality::Held>,
    /// The order of Aurora's "Places" lists.
    pub places_sort: PlacesSort,
    /// Aurora's Destinations window in its wide view (rail, cards and
    /// preview): the first time, then the last view chosen.
    pub destinations_wide: bool,
    pub invert_mouse: bool,
    /// Aurora extension: allow the left/right mouse chord on land and objects
    /// without a click action, in addition to our avatar. Off by default.
    pub world_mouse_walk: bool,
    /// Aurora extension, MMO-style mouse buttons: the right button's drag
    /// steers our avatar (the turn keys slide, the left button walks
    /// forward) and the left button held on our avatar orbits the camera,
    /// the other way round from the default. Off by default.
    pub mmo_mouse_buttons: bool,
    pub arrows_strafe: bool,
    /// The arrow keys (and Page Up / Down, Home) move the avatar while the
    /// chat bar has the keyboard, even with text in it; an empty bar always
    /// lets them through. The Legacy Viewer's `ArrowKeysAlwaysMove`, off by
    /// default (app_settings/settings.xml): with text in the bar the arrows
    /// move its cursor.
    pub arrow_keys_always_move: bool,
    /// Letter keys move the avatar (WASD) instead of starting the nearby
    /// chat. Firestorm's `LetterKeysAffectsMovementNotFocusChatBar`, on by
    /// default.
    pub letter_keys_move: bool,
    /// Avatars that walk backwards are drawn stepping back instead of
    /// turning around to face where they go (only on this screen). The
    /// Legacy Viewer's `FSDisableTurningAroundWhenWalkingBackwards`, off by
    /// default.
    pub walk_backwards_without_turning: bool,
    /// Selecting an object, or right-clicking it, while the camera is off the
    /// avatar turns the avatar to face it (the Legacy Viewer's
    /// FSTurnAvatarToSelectedObject, on; app/selection_turn.rs).
    pub turn_to_selected: bool,
    /// FSAvatarTurnSpeed: how much faster avatars turn while walking or
    /// standing, 0 (the default lag) to 100 % (world/body.rs; Debug Settings
    /// only).
    pub avatar_turn_speed: f32,
    /// AvatarRotateThresholdSlow: minimum body-facing difference at low
    /// movement speeds, in degrees (Legacy Viewer; Debug Settings only).
    pub avatar_rotate_threshold_slow: f32,
    /// AvatarRotateThresholdFast: minimum body-facing difference at high
    /// movement speeds, in degrees (Legacy Viewer; Debug Settings only).
    pub avatar_rotate_threshold_fast: f32,
    /// Hold Up to start flying (agent_jump, indra/newview/llviewerinput.cpp).
    /// Aurora splits AutomaticFly into independent takeoff/landing choices;
    /// both default to on.
    pub automatic_fly: bool,
    /// Hold Down on physical support to end flight (LLAgent::propagate,
    /// indra/newview/llagent.cpp), independently of automatic takeoff.
    pub automatic_land: bool,
    /// Always fly after a teleport (the Legacy Viewer's FSFlyAfterTeleport,
    /// off); a region that blocks flying still lands the avatar.
    pub fly_after_teleport: bool,
    /// The teleport screen offers Cancel even when the simulator says the
    /// teleport cannot be cancelled (the Legacy Viewer's FSAlwaysShowTPCancel,
    /// off). RLVa can still take it away; the simulator ignores the cancel of
    /// a teleport it will not cancel.
    pub always_show_tp_cancel: bool,
    /// After a teleport to another region, "Teleport completed from <SLURL>"
    /// in nearby chat (the Legacy Viewer's FSShowBackSLURL, on).
    pub show_back_slurl: bool,
    /// The crouch key stays down until pressed again (FSCrouchToggle, off).
    pub crouch_toggle: bool,
    /// Quickjump: jump and land without waiting for the pre-jump and landing
    /// animations (FSIgnoreFinishAnimation, off; Me › Quickjump too).
    pub quickjump: bool,
    /// The fly override's caution was shown (the Legacy Viewer's
    /// FirstUseFlyOverride notification, once ever). The override itself is
    /// never saved (`World::fly_override`).
    pub fly_override_warned: bool,
    /// A left click on an object whose click action is Sit does not sit
    /// (FSBlockClickSit, off); the menu's Sit still does.
    pub block_click_sit: bool,
    /// The rigged meshes with a touch script or a click action that a left
    /// click acts on: animated objects (animesh; on), rigged attachments we
    /// wear (off) and those of other avatars (off). Off, the click passes
    /// through them as in the Legacy Viewer, which has none of the three
    /// (scene/drawn.rs; Preferences › Mouse and keyboard, "Left click on
    /// rigged objects").
    pub rigged_click_animesh: bool,
    pub rigged_click_own: bool,
    pub rigged_click_others: bool,
    /// RenderVolumeSAProtection: prims and sculpts with a very large surface
    /// stop being drawn past a total each frame (scene/surface_area.rs; off).
    pub large_surface_protection: bool,
    /// RenderVolumeSAThreshold (75) and RenderSculptSAThreshold (150): the
    /// area at unit scale from which a prim or a sculpt counts (Debug
    /// Settings only, as in the Legacy Viewer).
    pub large_surface_prim_threshold: f32,
    pub large_surface_sculpt_threshold: f32,
    /// RenderVolumeSAFrameMax (5000): the total drawn each frame.
    pub large_surface_frame_max: f32,
    /// FSRevokePerms: revoke the permissions of an object we do not own
    /// when we sit on it (1), stand up from it (2), both (3) or never (0,
    /// the default) (app/revoke_on_sit.rs; Debug Settings only).
    pub revoke_permissions: u8,
    /// What a double click on the ground does (Preferences › Controls, the
    /// wolf menu › Me): nothing by default, as in the Legacy Viewer.
    pub double_click: crate::autopilot::DoubleClick,
    /// Allow the configured double-click action on scripted objects, except Sit (Legacy Viewer default: on).
    pub double_click_scripted: bool,
    pub follow: crate::autopilot::FollowSettings,
    /// Look-at: what we send of where we look, the crosshairs of where the
    /// avatars look, how our head follows the cursor (Preferences ›
    /// Privacy and Controls).
    pub lookat: crate::world::lookat::Settings,
    /// Selection and give beams: shown or not, their look, our colour
    /// (Preferences › Build, Aurora and Colors).
    pub beams: crate::world::beams::Settings,
    /// 0 off, 1 low, 2 medium, 3 high, 4 ultra
    pub shadow_quality: u8,
    /// Projectors cast shadows within the configured budget
    /// (Legacy Viewer RenderShadowDetail 2, "Sun/Moon + Projectors").
    pub projector_shadows: bool,
    /// Include lights worn by other residents (Preferences › Graphics).
    pub others_attached_lights: bool,
    /// Local lights drawn at most, the nearest in view first (Preferences ›
    /// Graphics, "Maximum nearby lights"; the Legacy Viewer's
    /// RenderLocalLightCount). 0 to the 64 the renderer holds, where the
    /// Legacy Viewer's slider goes to 8192 with 256 by default: every value
    /// from 64 up draws the same lights here. 8 in Potato, as the Legacy
    /// Viewer's Low.
    pub local_light_count: u32,
    /// Maximum simultaneous projector shadows, independent of local-light count.
    pub projector_shadow_limit: u8,
    /// Screen-space contact shadows of the sun or the moon, beyond the
    /// Legacy Viewer (contact_shadows.rs): what the shadow map is too coarse
    /// to show, where things touch. Off by default; only with the shadows.
    pub contact_shadows: bool,
    /// Soft sun shadows, experimental (aurora-render `soft_shadows.rs`): the
    /// penumbra widens with the distance of the caster, like the sun's in
    /// real life. Beyond the Legacy Viewer, off by default and in every
    /// graphics level; only with the shadows.
    pub soft_shadows: bool,
    /// With soft shadows, the size of the light: 1 = 2.3 degrees across (the
    /// real sun, 0.53 degrees, is a softness of 0.23), 0 = no size, up to 2. Without soft
    /// shadows it has no effect.
    pub shadow_softness: f32,
    /// How dark the sun's shadows are, 0 to 1: 1 = as the Legacy Viewer's,
    /// less lets the light through. Works with or without soft shadows.
    pub shadow_intensity: f32,
    /// 0 none, 1 FXAA, 2 MSAA 2x, 3 MSAA 4x, 4 MSAA 8x, 5 TAA, 6 SMAA (the
    /// default, RenderFSAAType 2 of Firestorm's High to Ultra levels in
    /// featuretable.txt), 7 AMD FSR 3.1 (beyond the Legacy Viewer)
    pub antialiasing: u8,
    /// Order of the blended faces (scene/blend_order.rs): 0 sorted object
    /// by object as the Legacy Viewer (the Potato and Low levels), 1 to 4
    /// the true order of their fragments at each pixel, beyond the Legacy
    /// Viewer, from its lightest precision to its finest
    /// (`aurora_render::BlendPrecision`: 1 fast, 2 balanced, 3 high, 4 full,
    /// the default), sorted under MSAA; 5 the stochastic transparency
    /// (aurora-render oit_stochastic.rs), an estimate of that order from 8
    /// random samples per pixel, under MSAA too.
    pub blend_order: u8,
    /// With FSR, its quality mode: 0 native AA, 1 quality (the default),
    /// 2 balanced, 3 performance, 4 ultra performance.
    pub fsr_quality: u8,
    /// With FSR, its sharpening (RCAS) in percent; 0 turns it off.
    pub fsr_sharpness: u32,
    /// With FSR, on a Mac: Apple MetalFX's temporal upscaler draws in its
    /// place (aurora-render metalfx.rs). Preferences shows it as its own
    /// anti-aliasing choice; the file keeps FSR, so the same settings read
    /// elsewhere draw with FSR. A choice of this computer's, not a graphics
    /// preset's.
    pub metalfx: bool,
    /// With MetalFX: it reads FSR's generated reactive mask (experimental,
    /// off by default; macOS 14.4 and later; aurora-render metalfx.rs). Like
    /// `metalfx`, this computer's.
    pub metalfx_reactive: bool,
    /// Frame generation (aurora-render frame_gen.rs, AMD FidelityFX Frame
    /// Interpolation): a frame made from each pair of drawn frames, shown
    /// between them. An Aurora addition (the Legacy Viewer has none),
    /// experimental and off by default; it follows the motion vectors TAA
    /// and FSR write, and needs Vulkan.
    pub fsr_fg: bool,
    /// On a Mac: Apple MetalFX's frame interpolator makes a frame between
    /// each two drawn (aurora-render metalfx_fg.rs, macOS 26 and later), with
    /// any anti-aliasing. An Aurora addition, experimental and off by
    /// default; `AURORA_METALFX_FG` overrides it for a run. Like `metalfx`,
    /// this computer's.
    pub metalfx_fg: bool,
    /// World resolution as a percentage of the window; HUDs and UI stay native.
    pub render_scale_percent: u32,
    /// "Match the display": the world follows the display's logical
    /// resolution (`auto_render_scale` of the window's scale factor), with
    /// `render_scale_percent` holding the resolved value. On by default on
    /// macOS, as the Legacy Viewer's RenderHiDPI 0 draws a Retina Mac's world
    /// (indra/newview/app_settings/settings.xml); off elsewhere, where the
    /// Legacy Viewer draws at the full resolution. With FSR, its mode sets
    /// the world's size instead.
    pub render_scale_auto: bool,
    /// Geometric specular anti-aliasing (common.wgsl `specular_aa_roughness`):
    /// highlights widened where the shading normal turns faster than a
    /// pixel, so they stop shimmering as the camera moves. An Aurora
    /// improvement, on by default.
    pub specular_aa: bool,
    /// The sky ambient keeps its colour at full strength (x 0.7), as the
    /// first PBR release lit it (tag Second_Life_Release#843866d-DRTVWR-559),
    /// instead of a softened ambient (pow 0.9, x 0.57) turned grey under
    /// linear and HDR skies (Environment::with_colored_ambient): warm or
    /// tinted skies colour the interiors again. Classic skies keep their
    /// colour either way and only take the 0.7 curve, a little brighter. An
    /// experimental setting, off by default.
    pub colored_sky_ambient: bool,
    /// Volumetric clouds (aurora-render `clouds.rs`) in the place of the
    /// Legacy Viewer's flat cloud layer: Aurora (true) or Legacy. Off by
    /// default until tried on modest GPUs.
    pub volumetric_clouds: bool,
    /// The sun's and the moon's shafts (aurora-render sun_shafts.rs): the
    /// sky's light around them streaked across the image, cut by what stands
    /// in front, with no visible mist. An Aurora feature (the Legacy Viewer
    /// has none), off by default.
    pub sun_rays: bool,
    /// Their strength, 0.05..1.
    pub sun_rays_strength: f32,
    /// 0 Khronos PBR Neutral, 1 ACES (RenderTonemapType: ACES by default,
    /// like the Legacy Viewer)
    pub tonemapper: u8,
    /// Share of the tone mapped color over the exposed linear one, on skies
    /// that are not classic (RenderTonemapMix, 0.7 like the Legacy Viewer).
    pub tonemap_mix: f32,
    /// "HDR and Emissive" (RenderDisableVintageMode, on by default, off in
    /// the Legacy Viewer's Low and LowMid levels): off, no exposure, tone
    /// mapping nor sharpening, no emissive on opaque PBR faces and 8-bit
    /// reflection probes (`RenderSettings::hdr`).
    pub hdr_emissive: bool,
    /// Optional frame rate cap (on by default at 60 images per second).
    pub fps_cap: bool,
    pub fps_limit: u32,
    /// Named graphics quality snapshots (#1218), independent of frame pacing.
    pub graphics_saved: std::collections::BTreeMap<String, crate::graphics_presets::saved::Saved>,
    /// The explicitly selected profile, retained while its quality is edited.
    pub graphics_saved_active: Option<String>,
    /// Lower cap while the window is not focused (on by default, as
    /// Firestorm yields BackgroundYieldTime every frame in the background).
    pub background_fps_cap: bool,
    pub background_fps_limit: u32,
    /// A window behind whose GPU frames crawl (another program in front
    /// keeps the card busy) stops drawing its 3D until it has the focus
    /// again, before Windows resets the card (app/busy_pause.rs). On by
    /// default; not in the Legacy Viewer.
    pub background_gpu_pause: bool,
    /// After a GPU device loss (a driver reset of the card, often caused
    /// by another program), a new window and device instead of closing
    /// (app/gpu_recovery.rs). On by default; the Legacy Viewer closes.
    pub gpu_recovery: bool,
    /// Gaming mode (app/gaming_mode.rs) ends by itself when the window
    /// comes back in front. On by default; not in the Legacy Viewer.
    pub gaming_mode_leave_on_focus: bool,
    /// Lower cap while the system is in Low Power Mode (on by default),
    /// and while the computer runs hot (experimental, off by default), each
    /// at 30 frames per second (power_saving.rs). Read where the system
    /// reports them (macOS); not in the Second Life viewer, Firestorm or
    /// Alchemy.
    pub low_power_fps_cap: bool,
    pub low_power_fps_limit: u32,
    pub heat_fps_cap: bool,
    pub heat_fps_limit: u32,
    /// Maximum live particles (0 = particles off).
    pub max_particles: u32,
    /// RenderAttachedParticles: the particles of what avatars wear (on;
    /// Preferences › Graphics, as the Legacy Viewer's).
    pub attached_particles: bool,
    /// RenderTrackerBeacon: the beacon and marker of a place or a friend
    /// tracked from the map (on; Debug Settings only, as there).
    pub tracker_beacon: bool,
    /// Avatars drawn (the nearest ones).
    pub max_avatars: u32,
    /// Ambient occlusion: 0 off, 1 low, 2 high (the levels of the Legacy
    /// method).
    pub ssao: u8,
    /// How the ambient occlusion is computed: 0 Legacy (the Legacy Viewer's
    /// screen-space occlusion), 1 GTAO.
    pub ao_method: u8,
    /// GTAO quality: 0 low, 1 medium, 2 high, 3 ultra.
    pub gtao_quality: u8,
    /// Local visual water, independent of simulator physics.
    pub water_effects: WaterEffectsSettings,
    /// With GTAO: screen-space indirect light (a visibility bitmask and one
    /// bounce of light from the surfaces around). Aurora's own, off by
    /// default.
    pub screen_indirect_light: bool,
    /// Its strength, 0 to 4 (1 = one physical bounce).
    pub screen_indirect_intensity: f32,
    /// Water reflections: 0 off, 1 low, 2 medium, 3 high, 4 ultra.
    pub water_reflections: u8,
    /// Mirrors: 0 off, 1 low, 2 medium, 3 high, 4 ultra.
    pub mirrors: u8,
    /// Reflection probes (RenderReflectionProbeLevel): 0 none (sky only),
    /// 1 manual, 2 manual + terrain, 3 full scene.
    pub reflection_probes: u8,
    /// Reflection probe cube slots (RenderReflectionProbeCount; 8..=256).
    pub probe_count: u32,
    /// How far automatic reflection probes are placed around the camera
    /// (m, 32 up to [`DRAW_DISTANCE_MAX`]), within the draw distance. The
    /// Legacy Viewer has no such limit (the draw distance); the largest
    /// value keeps its reach. 512 by default.
    pub probe_range: f32,
    /// How fast the kept reflection probes are recaptured once they all
    /// have a capture (captures a second, 5 to 60; 60 by default). A
    /// probe's first capture is not paced. Lower saves graphics time;
    /// reflections and the light the probes give update less often.
    pub probe_refresh: u32,
    /// RenderAvatarMaxComplexity: avatars above it show as grey silhouettes
    /// (0 = no limit; Firestorm's Ultra preset is 350 000).
    pub max_complexity: u32,
    /// RenderAutoMuteSurfaceAreaLimit: attachments' surface area (m²) above
    /// which an avatar also shows as a silhouette (0 = no limit; ignored
    /// without a complexity limit, as in LL).
    pub max_attachment_area: f32,
    /// ShowMyComplexityChanges: seconds the notices about our avatar
    /// complexity, and about the people around who may not see us fully,
    /// stay (0 = no notices). Off by default (the Legacy Viewer's
    /// settings.xml says 10): our complexity moving with the texture memory
    /// made them a notice every few seconds in 0.9.7 (#3381), and most
    /// people never asked for them.
    pub complexity_notice_seconds: u32,
    /// Avatars still loading: 0 particle cloud + progress bar under the name
    /// (Firestorm), 1 progress bar only (drawn as they load), 2 nothing.
    pub loading_avatars: u8,
    /// How other avatars appear while loading: 0 usual progressive display
    /// with `loading_avatars`, 1 camera-facing Aurora logo, 2 hidden until ready.
    pub avatar_loading_mode: u8,
    /// Aurora's own: while an avatar's worn objects are on their way, draw
    /// copies of the ones kept from the last time (world/avatar_cache), then
    /// the region's own.
    pub avatar_cache: bool,
    /// RenderAvatarComplexityMode: 0 limit everyone, 1 always show friends
    /// fully, 2 show only friends.
    pub complexity_mode: u8,
    /// AvatarPhysics: the bounce of the avatars that wear a physics layer
    /// (scene/body_physics.rs).
    pub avatar_physics: bool,
    /// RenderAvatarPhysicsLODFactor, 0 to 1: at 1 every avatar moves; below,
    /// avatars small on screen keep their shape; 0 stops the physics.
    pub avatar_physics_detail: f32,
    /// Per-avatar exceptions (LLRenderMuteList): avatar id -> 1 never render
    /// fully (silhouette), 2 always render fully.
    pub render_exceptions: Vec<(String, u8)>,
    /// Complexity in the name tags (FSTagShowARW, on), only for avatars over
    /// the limit (FSTagShowTooComplexOnlyARW, on), ours too (FSTagShowOwnARW, off).
    pub tag_complexity: bool,
    pub tag_complexity_too_complex_only: bool,
    pub tag_complexity_own: bool,
    /// The distance to the other avatars in their name tags (FSTagShowDistance,
    /// off), and their names coloured by it (FSTagShowDistanceColors, off),
    /// within the chat, within a shout or farther, as the radar colours them.
    pub tag_distance: bool,
    pub tag_distance_colors: bool,
    /// Display names (UseDisplayNames, on), the username with them
    /// (NameTagShowUsernames, on) as "Firstname Lastname"
    /// (FSNameTagShowLegacyUsernames, on), "Resident" hidden
    /// (FSTrimLegacyNames, on), name changes told in the chat
    /// (FSShowDisplayNameUpdateNotification, on).
    pub use_display_names: bool,
    pub show_usernames: bool,
    /// Which group titles the name tags show (GroupTitlesTagMode, all).
    pub group_titles: crate::world::names::GroupTitles,
    pub legacy_username_format: bool,
    pub trim_resident: bool,
    pub display_name_notices: bool,
    /// Screen-space reflections.
    pub ssr: bool,
    /// The precision of the normals the reflections read: 0 Automatic (High
    /// with the ray-traced reflections, Standard otherwise), 1 Standard,
    /// 2 High (aurora-render `NormalPrecision`). Apart from the graphics
    /// levels, like the ray tracing quality.
    pub normal_precision: u8,
    /// Preferences › Graphics › Ray tracing.
    pub ray_tracing: RayTracingSettings,
    /// The warning of Deluxe (RT) was shown and accepted once
    /// (ui/options.rs `deluxe_rt_warning`): choosing the level again
    /// applies it at once.
    pub deluxe_rt_warned: bool,
    /// The traced sun's shadows' softness: 1 the real sun's, 0 sharp
    /// (aurora-render `RtTuning`). Apart from `ray_tracing`, which the
    /// graphics levels set.
    pub rt_sun_softness: f32,
    /// The traced lamps' shadows' softness: 1 as measured, 0 sharp.
    pub rt_lamp_softness: f32,
    /// How many of the nearest lamps cast traced shadows.
    pub rt_shadow_lamps: u8,
    /// The traced indirect light's global illumination probes (aurora-render
    /// `RtTuning::probes`): more bounces, and no sky's light in a closed
    /// room. On by default; read only with the traced indirect light.
    pub rt_gi_probes: bool,
    /// The ray tracing quality, 0 Low, 1 Medium, 2 High (`RT_QUALITY_HIGH`,
    /// the default and Deluxe (RT)'s image): every traced effect stays on,
    /// traced with fewer samples, at a coarser grid for the indirect light
    /// (aurora-render `LampQuality` and `RtTuning::with_gi_quality`). Apart
    /// from the graphics levels, like the softness.
    pub rt_quality: u8,
    /// Anisotropic filtering: 1 (off), 2, 4, 8, 16.
    pub anisotropy: u16,
    /// Disk cache size (MB) for textures, meshes, animations, objects and inventory.
    pub cache_size_mb: u32,
    /// The folder the cache goes in, "" for the default one (the Legacy
    /// Viewer's CacheLocation): read at startup (cache_location.rs).
    pub cache_location: String,
    /// The folder holding the conversation transcripts, one folder per
    /// account inside, "" for the default one (InstantMessageLogPath).
    pub chat_log_location: String,
    /// Each account's transcripts folder and yes to sharing, per grid
    /// (`chat_log::account_key`, `<grid>/<agent id>`); None keeps the former
    /// shared transcript folder & layout until the first login.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) chat_log_accounts: Option<std::collections::BTreeMap<String, chat_log::Preferences>>,
    /// Former pre-split global folder & layout preserved so every account that
    /// upgrades without an entry inherits them instead of losing the folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) chat_log_legacy_default: Option<chat_log::Preferences>,
    /// Runtime transcript folder & layout belong to this account after login
    /// (its key in `chat_log_accounts`).
    #[serde(skip)]
    pub(crate) chat_log_account: Option<String>,
    /// The most the simulators may send, all channels together, in kb/s
    /// (ThrottleBandwidthKBPS: the Second Life viewer's default,
    /// `aurora_net::throttle::DEFAULT_KBPS`; the top of the range is
    /// Aurora's, `MAX_SETTING_KBPS`).
    pub bandwidth_kbps: u32,
    /// How many asset downloads may be under way at once (Preferences ›
    /// Network and cache): automatic follows the link, or stays limited
    /// when a network adapter known to drop under it is present
    /// (`net_adapters.rs`). A change applies at once.
    pub download_connections: DownloadConnections,
    /// The number of `DownloadConnections::Custom`
    /// (`aurora_net::CUSTOM_FETCH_SLOTS`). Kept as chosen with an adapter
    /// that allows fewer: `net_adapters::resolve` applies its ceiling.
    pub downloads_at_once: u32,
    /// Connect only to the region we are in (the Legacy Viewer's
    /// FSDisableNeighbourRegionConnections, off): the neighbours are not
    /// shown nor their nearby voice heard (`voice.rs`), and crossings on
    /// foot or in vehicles are less reliable.
    pub no_neighbour_regions: bool,
    /// Preferences › Network and cache › Proxy (the Legacy Viewer's
    /// floater_preferences_proxy.xml): read at startup (`proxy.rs`), applied
    /// at the next start. The SOCKS 5 user name and password are in the
    /// credential store (`credentials::store_proxy`), never here.
    pub proxy: aurora_proxy::ProxySettings,
    pub parcel_visibility: crate::world::parcel_visibility::Settings,
    /// Width of the chat island of the bottom islands (px, 0 = the default
    /// of the screen's width, `ui::bars::dock::default_chat_width`).
    pub chat_island_width: f32,
    /// The bars. While an account is logged in, its own
    /// (interface_account.rs); the file keeps the ones last used, which an
    /// account with none of its own starts from.
    /// None delays migration until the first account enters the world.
    #[serde(rename = "toolbar_common", default)]
    pub toolbar: Option<crate::ui::toolbar::ToolbarSettings>,
    /// Preset identity and its last confirmed snapshot; never exported in a notecard.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::ui::toolbar::selection::or_none"
    )]
    pub(crate) toolbar_selection: Option<crate::ui::toolbar::selection::Selection>,
    /// Keep the earlier per-account layouts through saves made before login.
    #[serde(rename = "toolbar", default, skip_serializing_if = "std::collections::HashMap::is_empty")]
    pub(crate) legacy_toolbars: std::collections::HashMap<uuid::Uuid, crate::ui::toolbar::ToolbarSettings>,
    /// Volumes and toggles (Firestorm volume panel).
    pub audio: AudioSettings,
    /// Parcel media and media on a prim.
    pub media: crate::media::MediaSettings,
    /// Name tag, minimap and chat colors (Firestorm color preferences).
    pub colors: ColorSettings,
    /// Rebindable keyboard / mouse controls.
    pub keybinds: crate::keybinds::KeyBindings,
    /// Bumped when defaults change in a way that must reach existing settings
    /// (missing in older files: 0).
    #[serde(default)]
    pub settings_version: u32,
    /// The file as a newer Aurora wrote it, to write it back without losing
    /// what this build does not know (`tolerant::merge_over_newer`).
    #[serde(skip)]
    pub(crate) newer_file: Option<std::sync::Arc<NewerFile>>,
    /// No settings file existed: the graphics level is chosen for the
    /// graphics card once it is known (`graphics_presets::for_machine`).
    #[serde(skip)]
    pub new_profile: bool,
    /// settings.json was there but could not be read at the start (another
    /// program held it): this session runs on the defaults and never writes
    /// over the player's file, rather than taking it for a first launch.
    #[serde(skip)]
    pub(crate) save_blocked: bool,
    /// The keyboard's defaults were placed for a layout that may only stand
    /// in for the active one (a new profile). Keep this pending across a save and restart until the window hears its layout.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub defaults_follow_reported_layout: bool,
}

/// The default strength of GTAO's indirect light: at 1 (one physical
/// bounce) it hardly shows in the demo's coloured corner, at 2 a glow starts
/// around the foot of objects, at 4 it is grainy (captures of 2026-10-17).
pub(crate) const SCREEN_INDIRECT_INTENSITY: f32 = 1.5;

/// The default shadow softness, 0.25 (a light about 0.6 degrees across, close
/// to the real sun (0.53 degrees, a softness of 0.23); 1 is 2.3 degrees), and the range of the slider.
pub(crate) const SHADOW_SOFTNESS: f32 = 0.25;
pub(crate) const SHADOW_SOFTNESS_MAX: f32 = 2.0;
/// The shadows as the Legacy Viewer draws them.
pub(crate) const SHADOW_INTENSITY: f32 = 1.0;

/// Limits of Preferences › Appearance › Text size, a multiplier of every
/// interface font. The Legacy Viewer stops at +2 points (FSFontSizeAdjustment,
/// panel_preferences_UI.xml, about 1.2×); Aurora goes up to twice the size for
/// visually impaired users (#1227), on top of the interface scale.
pub(crate) const FONT_SCALE_MIN: f32 = 0.8;
pub(crate) const FONT_SCALE_MAX: f32 = 2.0;

/// The default strength of the bloom (half of the light over its threshold).
pub(crate) const BLOOM_STRENGTH: f32 = 0.5;
/// Planet curvature's radius (km): the Earth's, and the slider's range.
pub(crate) const PLANET_RADIUS_KM: f32 = aurora_render::curvature::EARTH_RADIUS / 1000.0;
pub(crate) const PLANET_RADIUS_KM_RANGE: std::ops::RangeInclusive<f32> =
    aurora_render::curvature::RADIUS_MIN / 1000.0..=aurora_render::curvature::RADIUS_MAX / 1000.0;

/// The sun's and the moon's rays' strength (`Settings::sun_rays_strength`).
pub(crate) const SUN_RAYS_STRENGTH_DEFAULT: f32 = 0.5;
pub(crate) const SUN_RAYS_STRENGTH: std::ops::RangeInclusive<f32> = 0.05..=1.0;

/// RenderTonemapMix's default (settings.xml).
pub(crate) const TONEMAP_MIX: f32 = 0.7;

/// The longest group chat snooze, as the Legacy Viewer's (GroupSnoozeTime,
/// an S32 of seconds).
pub(crate) const GROUP_SNOOZE_MAX_MINUTES: u32 = i32::MAX as u32 / 60;

/// RenderMaxTextureResolution's default and top (settings.xml,
/// MAX_IMAGE_SIZE_DEFAULT), and the choices of its dropdown
/// (panel_preferences_graphics1.xml).
pub(crate) const MAX_TEXTURE_RESOLUTION: u32 = 2048;
pub(crate) const MAX_TEXTURE_RESOLUTIONS: [u32; 3] = [512, 1024, MAX_TEXTURE_RESOLUTION];

/// A maximum texture resolution as one of the dropdown's choices, never
/// above what was asked (the Legacy Viewer clamps it to 512..2048).
pub(crate) fn max_texture_resolution_choice(v: u32) -> u32 {
    MAX_TEXTURE_RESOLUTIONS
        .into_iter()
        .rev()
        .find(|&c| c <= v)
        .unwrap_or(MAX_TEXTURE_RESOLUTIONS[0])
}

const SETTINGS_VERSION: u32 = 59;

/// The world render percentage that draws at the display's logical
/// resolution, as the Legacy Viewer does on a Mac with RenderHiDPI 0: 50 on
/// a 2× display, 67 on 1.5× and 100 on 1×. Rounded, then kept in the
/// setting's range (a 3× display stays at 50); an unreadable scale leaves
/// the world native.
pub fn auto_render_scale(scale_factor: f64) -> u32 {
    if !scale_factor.is_finite() || scale_factor <= 0.0 {
        return 100;
    }
    (100.0 / scale_factor).round().clamp(50.0, 100.0) as u32
}

/// `settings.json` from a newer build: the document, what this build loaded
/// from it, and the top-level keys to leave as they were unless changed here
/// (those this build could not read, and the version).
#[derive(Debug)]
pub(crate) struct NewerFile {
    theirs: serde_json::Value,
    loaded: serde_json::Value,
    kept: Vec<String>,
}

/// RGBA color (sRGB, straight alpha).
pub type Rgba = [u8; 4];

const fn hex(v: u32) -> Rgba {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8, 255]
}

/// Firestorm color preferences (colors.xml names in comments); defaults
/// follow the Aurora skin palette.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct ColorSettings {
    // name tags
    /// Display names colored by who the avatar is to us (me, friend, Linden,
    /// blocked), on the plates and the classic tags; off, every name is in
    /// the theme's ink. On by default since 2026-10-28 (the human's choice:
    /// friends stand out in a crowd), as the Legacy Viewer always colors them
    /// (LLVOAvatar::getNameTagColor).
    pub relation_names: bool,
    pub tag_me: Rgba,
    pub tag_friend: Rgba,
    pub tag_muted: Rgba,
    pub tag_linden: Rgba,
    // minimap
    pub map_me: Rgba,
    pub map_other: Rgba,
    pub map_friend: Rgba,
    pub map_linden: Rgba,
    pub map_muted: Rgba,
    pub map_ranges: bool,
    pub map_whisper_on: bool,
    pub map_say_on: bool,
    pub map_shout_on: bool,
    pub map_whisper: Rgba,
    pub map_say: Rgba,
    pub map_shout: Rgba,
    // chat messages
    pub chat_mine: Rgba,
    pub chat_others: Rgba,
    pub chat_objects: Rgba,
    pub chat_friends: Rgba,
    pub chat_linden: Rgba,
    pub chat_muted: Rgba,
    pub chat_system: Rgba,
    /// Script errors (DEBUG_CHANNEL).
    pub chat_errors: Rgba,
    pub chat_object_im: Rgba,
    /// llOwnerSay.
    pub chat_owner: Rgba,
    pub chat_urls: Rgba,
    /// secondlife:/// links.
    pub chat_slurl: Rgba,
    /// llRegionSayTo.
    pub chat_direct: Rgba,
    /// FSBeyondNearbyChatColorDiminishFactor (0.8): the opacity of a nearby
    /// line said beyond the say range, 1 as bright as the others.
    pub chat_beyond_range: f32,
    // sender names
    pub sender_avatar: Rgba,
    pub sender_object: Rgba,
    // chat mentions
    pub mention_text: Rgba,
    pub mention_residents: Rgba,
    pub mention_me: Rgba,
}

impl ColorSettings {
    /// Aurora's default violets become Heartcore's defaults (version 59).
    fn redden(&mut self) {
        let new = Self::default();
        for (color, violet, red) in [
            (&mut self.tag_friend, 0x818CF8, new.tag_friend),
            (&mut self.map_me, 0x8B5CF6, new.map_me),
            (&mut self.chat_friends, 0x818CF8, new.chat_friends),
            (&mut self.chat_object_im, 0xA78BFA, new.chat_object_im),
            (&mut self.sender_avatar, 0xC4B5FD, new.sender_avatar),
            (&mut self.mention_residents, 0x8B5CF6, new.mention_residents),
            (&mut self.mention_me, 0x4F46E5, new.mention_me),
        ] {
            if *color == hex(violet) {
                *color = red;
            }
        }
    }
}

impl Default for ColorSettings {
    fn default() -> Self {
        ColorSettings {
            relation_names: true,
            tag_me: hex(0xFFFFFF),
            tag_friend: hex(0xFF9CA9),
            tag_muted: hex(0x6F7BA0),
            tag_linden: hex(0xF472B6),
            map_me: hex(0xDC2742),
            map_other: hex(0x4ADE80),
            // gold since version 52: the colour of the friends' tags and chat
            // lines sank into the map tiles
            map_friend: hex(0xFBBF24),
            map_linden: hex(0xF472B6),
            map_muted: hex(0x6F7BA0),
            map_ranges: true,
            map_whisper_on: true,
            map_say_on: true,
            map_shout_on: true,
            map_whisper: hex(0x6CC24A),
            map_say: hex(0x6CC24A),
            map_shout: hex(0xE0661A),
            chat_mine: hex(0x9AA6C6),
            chat_others: hex(0xE8EDFB),
            chat_objects: hex(0x4ADE80),
            chat_friends: hex(0xFF9CA9),
            chat_linden: hex(0xF472B6),
            chat_muted: hex(0x6F7BA0),
            chat_system: hex(0x9AA6C6),
            chat_errors: hex(0xF87171),
            chat_object_im: hex(0xE9A3AD),
            chat_owner: hex(0xFCD34D),
            chat_urls: hex(0x5EEAD4),
            // every clickable link of a text (web, place, avatar, group)
            // shares the brand teal
            chat_slurl: hex(0x5EEAD4),
            chat_direct: hex(0xFB923C),
            chat_beyond_range: 0.8,
            sender_avatar: hex(0xFFADB8),
            sender_object: hex(0x4ADE80),
            mention_text: hex(0xFCD34D),
            mention_residents: hex(0xDC2742),
            mention_me: hex(0xA8162F),
        }
    }
}

/// Index of the voice channel in the audio settings (`audio_channels`).
pub const VOICE_CHANNEL: usize = 6;

/// Audio channels in Firestorm's order: Main, Interface, Ambient, Sounds,
/// Music, Multimedia, Voice.
pub fn audio_channels() -> [&'static str; 7] {
    [
        aurora_i18n::tr!("settings-main"),
        aurora_i18n::tr!("common-interface"),
        aurora_i18n::tr!("common-ambient"),
        aurora_i18n::tr!("common-sounds"),
        aurora_i18n::tr!("common-music"),
        aurora_i18n::tr!("settings-multimedia"),
        aurora_i18n::tr!("common-voice"),
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct AudioSettings {
    pub explorer: crate::ui::sound_explorer::Filters,
    /// VoiceEarLocation, VoiceAutomaticGainControl, VoiceEchoCancellation and
    /// VoiceNoiseSuppressionLevel (panel_preferences_sound.xml).
    pub voice_ear: VoiceEar,
    pub voice_automatic_gain: bool,
    pub voice_echo_cancellation: bool,
    pub voice_noise_suppression: u8,
    pub lip_sync: bool,
    pub voice_visualizer: bool,
    pub voice_visualizer_self: bool,
    pub voice_visualizer_dot: bool,
    pub voice_visualizers_in_calls: bool,
    pub conversation_voice_indicator: bool,
    /// Volume 0..1 per channel (`AUDIO_CHANNELS`).
    pub volume: [f32; 7],
    /// The volume sliders follow a loudness curve instead of the gain
    /// (issue #463, off; `widgets::volume_slider`). The stored volumes stay
    /// linear gains either way.
    pub perceptual_volume: bool,
    pub muted: [bool; 7],
    /// Channel enabled (checkbox; the master has none).
    pub enabled: [bool; 7],
    /// FSAutoUnmuteAmbient / FSAutoUnmuteSounds: a teleport unmutes the
    /// ambient sounds / the sound effects (off, as there; a line in the
    /// nearby chat says so).
    pub auto_unmute_ambient: bool,
    pub auto_unmute_sounds: bool,
    /// Play the parcel music automatically when entering a parcel
    /// (FSParcelMusicAutoPlay, off by default: the radio toggle starts it).
    pub music_autoplay: bool,
    /// Fade the parcel music when its station changes (the Legacy Viewer's
    /// FSFadeAudioStream, on), over these seconds in and out
    /// (FSAudioMusicFadeIn 3, FSAudioMusicFadeOut 2; 0 to 10).
    pub music_fade: bool,
    pub music_fade_in: f32,
    pub music_fade_out: f32,
    /// Play parcel media automatically.
    pub media_autoplay: bool,
    /// Cut every sound while the window is minimised (MuteWhenMinimized, off).
    pub mute_when_minimized: bool,
    /// Output device name (empty = system default).
    pub output_device: String,
    /// Voice-only output device, the counterpart of the Legacy Viewer's
    /// `VoiceOutputAudioDevice` (`LLPanelVoiceDeviceSettings`,
    /// indra/newview/llpanelvoicedevicesettings.cpp). Two deliberate
    /// differences: empty follows Aurora's `output_device`, where the Legacy
    /// Viewer's "Default" is the system's default playout device
    /// (indra/llwebrtc/llwebrtc.cpp); and a chosen device that is missing is
    /// kept, voice playing on `output_device` until it comes back, where the
    /// Legacy Viewer's panel rewrites the setting to "Default".
    pub voice_output_device: String,
    /// Microphone name (empty = system default).
    pub input_device: String,
    /// Connect to voice chat.
    pub voice_enabled: bool,
    /// Microphone button of the bottom bar: false = toggle (click on / click
    /// off), true = hold to talk (Firestorm PushToTalkToggle inverted).
    pub mic_hold: bool,
    /// Close the microphone while muted, so that a Bluetooth headset leaves
    /// its hands-free mode (StopMicCaptureWhenMuted, the LL viewer 26.5's
    /// "Bluetooth only: Better in-world audio", on; off is "Better voice":
    /// open the whole time voice is on).
    pub stop_mic_when_muted: bool,
    /// Microphone gain (0..2).
    pub mic_gain: f32,
    /// Collision sounds (EnableCollisionSounds, on).
    pub collision_sounds: bool,
    /// Sounds of other avatars' gestures (EnableGestureSounds, on).
    pub gesture_sounds: bool,
    /// Where world sounds and media are heard from: the camera or the
    /// avatar (MediaSoundsEarLocation, panel_preferences_sound.xml; camera).
    pub media_sounds_ear: VoiceEar,
    /// Doppler shift of moving world sounds, 0 (off) to 2: the Legacy
    /// Viewer's is a fixed 1 (AUDIO_LEVEL_DOPPLER, llvieweraudio.cpp).
    pub doppler: f32,
    /// World sounds muffled behind walls and objects (Aurora's own, on;
    /// off: heard unobstructed, as in the Legacy Viewer).
    pub sound_occlusion: bool,
    /// Interface sounds (IM, money, teleport, windows, menus, typing...;
    /// Firestorm's PlayModeUISnd* defaults).
    pub ui_sounds: bool,
    /// Each interface sound: played or not, asset (UISnd* / PlayModeUISnd*).
    pub ui: crate::ui_sound::UiSoundSettings,
    /// Saved music stream URLs (FSStreamList "audio", FIRE-593), offered by
    /// the "Sound" tab of About Land.
    pub saved_streams: Vec<String>,
    /// Decline every incoming group / conference / resident voice call
    /// (VoiceCallsRejectGroup / AdHoc / P2P, off).
    pub reject_group_calls: bool,
    pub reject_adhoc_calls: bool,
    pub reject_p2p_calls: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        AudioSettings {
            explorer: Default::default(),
            voice_ear: VoiceEar::Camera,
            voice_automatic_gain: true,
            voice_echo_cancellation: true,
            voice_noise_suppression: 4,
            lip_sync: true,
            voice_visualizer: true,
            voice_visualizer_self: true,
            voice_visualizer_dot: true,
            voice_visualizers_in_calls: true,
            conversation_voice_indicator: true,
            volume: [0.8, 0.5, 0.5, 0.5, 0.4, 0.5, 0.7],
            perceptual_volume: false,
            muted: [false; 7],
            enabled: [true; 7],
            auto_unmute_ambient: false,
            auto_unmute_sounds: false,
            music_autoplay: false,
            music_fade: true,
            music_fade_in: 3.0,
            music_fade_out: 2.0,
            media_autoplay: false,
            mute_when_minimized: false,
            output_device: String::new(),
            voice_output_device: String::new(),
            input_device: String::new(),
            voice_enabled: true,
            mic_hold: false,
            stop_mic_when_muted: true,
            mic_gain: 1.0,
            collision_sounds: true,
            gesture_sounds: true,
            media_sounds_ear: VoiceEar::Camera,
            doppler: 1.0,
            sound_occlusion: true,
            ui_sounds: true,
            ui: Default::default(),
            saved_streams: Vec::new(),
            reject_group_calls: false,
            reject_adhoc_calls: false,
            reject_p2p_calls: false,
        }
    }
}

/// VoiceEarLocation and MediaSoundsEarLocation (panel_preferences_sound.xml):
/// the same two choices for voice and for sounds and media.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum VoiceEar {
    #[default]
    Camera,
    Avatar,
}

impl AudioSettings {
    /// What the enable box of a channel switches. The voice one is the voice
    /// connection itself, microphone included (EnableVoiceChat of
    /// panel_preferences_sound.xml and panel_volume_pulldown.xml).
    pub fn channel_box(&mut self, i: usize) -> &mut bool {
        if i == VOICE_CHANNEL {
            &mut self.voice_enabled
        } else {
            &mut self.enabled[i]
        }
    }

    /// The state of [`AudioSettings::channel_box`].
    pub fn channel_on(&self, i: usize) -> bool {
        if i == VOICE_CHANNEL { self.voice_enabled } else { self.enabled[i] }
    }

    pub fn world_voice_visualizer(&self, own: bool, in_call: bool, mouselook: bool) -> bool {
        self.voice_visualizer && (!in_call || self.voice_visualizers_in_calls) && (!own || (self.voice_visualizer_self && !mouselook))
    }
    pub fn mic_processing(&self) -> aurora_audio::MicProcessing {
        aurora_audio::MicProcessing {
            automatic_gain: self.voice_automatic_gain,
            echo_cancellation: self.voice_echo_cancellation,
            noise_suppression: self.voice_noise_suppression.min(4),
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            area_search: Default::default(),
            language: "default".into(),
            language_is_public: true,
            custom_language: false,
            custom_language_file: String::new(),
            browser_home_page: crate::ui::web_browser::DEFAULT_HOME.into(),
            browser_behavior: BrowserBehavior::default(),
            show_stand_fly_panel: true,
            show_huds: true,
            sun_beacon: false,
            moon_beacon: false,
            beacons: Default::default(),
            world_overlays: Default::default(),
            debug: DebugView::default(),
            build: Default::default(),
            camera: Default::default(),
            crosshair: Default::default(),
            pointer: Default::default(),
            auto_hover_height: false,
            auto_hover_offset: 0.0,
            crouch_hover_glide: crate::world::hover_height::DEFAULT_CROUCH_GLIDE,
            hover_height_accounts: None,
            hover_height_account: None,
            contacts: Default::default(),
            radar: Default::default(),
            friends_list: Default::default(),
            inventory: Default::default(),
            texture_library: Default::default(),
            gestures: Default::default(),
            shape_show_hints: true,
            shape_height_feet: false,
            customize_animation: true,
            appearance_camera_movement: true,
            bento_idle: false,
            imports: Default::default(),
            script_editor: Default::default(),
            username: String::new(),
            remember_username: true,
            last_login: None,
            remember_password: false,
            debug_settings_changed_only: false,
            debug_settings_warning_ignored: false,
            grid: GridChoice::SecondLife,
            unencrypted_logins: Vec::new(),
            start_location: "last".into(),
            start_region: String::new(),
            draw_distance: 96.0,
            draw_distance_stepping: false,
            draw_distance_stepping_interval: 20,
            draw_stepping: None,
            autotune: Default::default(),
            autotune_hold: None,
            test_hold: None,
            gpu_adapter: String::new(),
            gpu_driver_dismissed: String::new(),
            allow_overlays: false,
            vsync: false,
            direct_present: false,
            shadows: true,
            time_of_day: 0,
            env_manual_transition: 0.0,
            env_persist: true,
            env_lists_by_name: false,
            sea: Default::default(),
            night_sky: Default::default(),
            night_sky_place: Default::default(),
            night_sky_latitude: crate::world::night_sky::LATITUDE as f32,
            night_sky_longitude: crate::world::night_sky::LONGITUDE as f32,
            night_sky_hour: Default::default(),
            night_sky_gain: crate::world::night_sky::DEFAULT_GAIN,
            night_sky_milky_way: crate::world::night_sky::DEFAULT_MILKY_WAY,
            exposure: 1.0,
            sharpen: 0.4,
            glow: true,
            bloom: false,
            bloom_strength: BLOOM_STRENGTH,
            planet_curvature: false,
            planet_radius_km: PLANET_RADIUS_KM,
            occlusion_culling: true,
            lod_factor: 2.0,
            lod_repair: false,
            lod_lighten: true,
            lod_worn_original: true,
            lod_worn_distance: crate::scene::WORN_NEAR,
            smooth_lod: true,
            tree_lod_factor: 0.5,
            object_fade: true,
            texture_budget_auto: true,
            texture_budget_mb: 1536,
            max_texture_resolution: MAX_TEXTURE_RESOLUTION,
            adaptive_texture_loading: 0,
            prioritize_world_textures: false,
            pbr_enabled: true,
            ui_scale: 1.0,
            bar_scale: 1.0,
            particle_filters: Default::default(),
            snap_windows: true,
            title_buttons: Default::default(),
            // First launch (no settings file): the radar (People on its
            // first tab, top left), the mini-map (top right) and
            // Conversations (bottom right) are open, as asked by the human;
            // the other windows wait for their button. A saved file keeps
            // what was open at exit, Performance aside (`show_perf`).
            show_perf: false,
            show_chat: true,
            show_minimap: true,
            nearby_chat_window: NearbyChatWindow::Docked,
            show_camera_controls: false,
            show_movement_controls: false,
            standalone_place_details: false,
            inspect_columns: crate::ui::inspect::ALL_COLUMNS,
            inspect_avatar_columns: crate::ui::inspect::AVATAR_COLUMNS,
            stage_light: false,
            tp_history_zone: HistoryZone::Slt,
            confirm_teleports: true,
            confirm_no_transfer_settings: true,
            confirm_object_bonus: true,
            confirm_return_to_owner: true,
            confirm_attachment_drop: true,
            confirm_script_modify: true,
            confirm_close_all_ims: true,
            confirm_merchant_move: true,
            confirm_merchant_active_change: true,
            confirm_merchant_clear_version: true,
            confirm_merchant_listing_delete: true,
            confirm_merchant_unlist: true,
            region_check_texture_heights: true,
            confirm_payments: true,
            payment_confirm_threshold: 200,
            payment_received_opens: crate::world::payments::Opens::Friends,
            payment_sent_opens: crate::world::payments::Opens::Never,
            notify_money_received: false,
            notify_direct_payment: true,
            notify_direct_above: false,
            notify_direct_threshold: 200,
            notify_money_above: false,
            notify_money_threshold: 200,
            balance_shows_received: true,
            balance_shows_spent: true,
            maps: MapSettings::default(),
            search: Default::default(),
            show_people: true,
            people_tab: 0,
            show_inventory: false,
            show_appearance: false,
            appearance_fill_previews: false,
            wearable_favorites_sort: Default::default(),
            wearable_favorites_order: Default::default(),
            appearance_tab: 0,
            appearance_outfit_sort: Default::default(),
            show_ao: false,
            ao: Default::default(),
            bridge: Default::default(),
            friends_only: Default::default(),
            parcel_music_accounts: Default::default(),
            snapshot: Default::default(),
            dof: Default::default(),
            motion_blur: Default::default(),
            loading_backdrop: true,
            mouse_sensitivity: 1.0,
            window_width: 1600,
            window_height: 900,
            window_x: None,
            window_y: None,
            window_maximized: false,
            window_display: None,
            window_display_recovery: true,
            window_fullscreen: false,
            mfa_hash: String::new(),
            mfa_hash_for: None,
            font: crate::ui::fonts::DEFAULT.into(),
            font_scale: 1.0,
            chat_font_scale: 1.0,
            chat_timestamps_nearby: true,
            chat_timestamps_im: true,
            show_chat_channel: false,
            show_recent_emojis: false,
            recent_emojis_toggle: RecentEmojisToggle::RightClick,
            script_errors_in_chat: true,
            script_errors_to_channel: false,
            script_errors_channel: 1,
            compact_automated_chat: false,
            group_emotes: false,
            chat_show_usernames: false,
            compact_im_system_lines: false,
            blocked_chat: BlockedChat::Hidden,
            mark_unnamed_objects: false,
            chat_keep_focus: true,
            chat_enter_toggles: false,
            chat_enter_last_field: false,
            chat_gesture_autocomplete: true,
            chat_name_prediction: true,
            colon_emote: false,
            auto_close_ooc: false,
            chat_mention_autocomplete: true,
            chat_bar: ChatBar::Always,
            show_contacts_tab: true,
            conversations_own_windows: false,
            send_typing_state: true,
            play_typing_anim: true,
            play_chat_anim: true,
            type_during_emote: false,
            typing_in_name_tags: true,
            typing_chevron: false,
            chat_bubble_opacity: 0.5,
            floating_text_fade_distance: 8.0,
            floating_text_fade_range: 4.0,
            floating_text_background: FloatingTextBackground::Off,
            floating_text_background_opacity: 0.75,
            floating_text_hover_highlight: false,
            window_opacity_active: 1.0,
            window_opacity_inactive: 1.0,
            conversations_opacity: 1.0,
            conversations_active_opacity_override: false,
            bar_opacity: 1.0,
            menu_opacity: 1.0,
            console_opacity: crate::ui::surface_opacity::CONSOLE,
            minimap_opacity: crate::ui::surface_opacity::MINIMAP,
            flash_unread_conversations: true,
            conversation_unread_mark: UnreadMark::Tick,
            chat_latest_button: true,
            flash_conversations_button: true,
            flash_conversations_nearby: true,
            announce_incoming_im: false,
            unread_ims_in_window_title: false,
            chat_thumbnails: ChatThumbnails::ChatBar,
            chat_thumbnails_flash: true,
            chat_thumbnails_scroll: false,
            flash_on_message: true,
            flash_on_object_im: true,
            flash_on_script_dialog: false,
            script_dialog_limit: crate::world::script_dialog_limit::Limit::PerChannel,
            system_notifications: false,
            system_notifications_when_active: false,
            chat_toast_seconds: 20.0,
            chat_console_max_lines: 40,
            chat_lines_direction: ChatLinesDirection::Auto,
            toast_friends_online: true,
            friends_online_in_chat: false,
            presence_position: PresencePosition::TopRight,
            friend_request_prompt: true,
            region_message_prompt: true,
            toast_im: true,
            toast_group_im: false,
            ims_in_notification_center: false,
            im_toast_seconds: 30.0,
            toast_gap: TOAST_GAP,
            notification_width: 0.0,
            log_im: true,
            log_nearby: false,
            log_conversations: true,
            conversation_log: Default::default(),
            reopen_ims: false,
            log_show_history: true,
            chat_service_history: true,
            log_dated_names: false,
            log_import_at_login: true,
            log_legacy_layout: false,
            warn_external_links: true,
            trusted_sites: Default::default(),
            mute_all_groups: false,
            mute_groups_without_notices: false,
            group_notices_in_chat: true,
            group_notice_subjects_in_chat: true,
            group_snooze_minutes: 15,
            group_snooze_ask: false,
            report_blocks: false,
            mute_list_limit: crate::world::mutes::MUTE_LIMIT_DEFAULT,
            show_joined_group_invitations: false,
            script_count_alert: false,
            script_count_threshold: 100,
            sim_version_alert: false,
            hide_object_returns: false,
            object_im_filter: Default::default(),
            omnifilter: Default::default(),
            anti_spam: Default::default(),
            rlva: Default::default(),
            pose_stand: Default::default(),
            autoresponse: Default::default(),
            autoresponse_imported: false,
            autoresponse_account: None,
            interface_account: None,
            keywords: Default::default(),
            spelling: Default::default(),
            auto_replace: false,
            name_tag_distance: 64.0,
            show_own_name_tag: true,
            show_friend_name_tags: true,
            show_other_name_tags: true,
            temporary_name_tags: false,
            name_tag_show_seconds: 10.0,
            profile_rights: true,
            place_bar_stretch: true,
            place_bar_rights_text: false,
            favorites_access: FavoritesAccess::Menu,
            favorites_row_folded: false,
            system_island: SystemIsland::default(),
            show_name_tags: true,
            immersive_name_tags: false,
            immersive_huds: true,
            show_net_stats: false,
            show_balance: true,
            hover_tips: HoverTips::default(),
            synchronize_animations: false,
            use_bridge: true,
            sort_received_items: false,
            received_items_since: 0,
            notify_deliveries: true,
            auto_accept_inventory: false,
            auto_accept_inventory_chat: true,
            auto_accept_inventory_notify: true,
            show_accepted_in_inventory: false,
            region_restart: Default::default(),
            reduce_motion: false,
            preview_camera_buttons: false,
            color_blindness: crate::colorblind::Deficiency::Off,
            color_blindness_strength: 1.0,
            high_contrast: false,
            disable_glass: false,
            scroll_bars: crate::scroll_bars::ScrollBars::DEFAULT,
            interface_colors: Default::default(),
            compact_controls: false,
            compact_movement_controls: false,
            camera_shots: Vec::new(),
            camera_views: Default::default(),
            plates_friends_only_full: false,
            plates_friend_tint: true,
            plates_hover_expand: true,
            plate_click: PlateClick::Nothing,
            plate_shift_click: PlateClick::Nothing,
            plate_ctrl_click: PlateClick::Nothing,
            chat_style: ChatStyle::Aurora,
            chat_column_collapsed: false,
            link_previews: Default::default(),
            conversation_options: Default::default(),
            photo_held: None,
            places_sort: PlacesSort::Visit,
            destinations_wide: true,
            invert_mouse: false,
            arrows_strafe: false,
            world_mouse_walk: false,
            mmo_mouse_buttons: false,
            arrow_keys_always_move: false,
            letter_keys_move: true,
            walk_backwards_without_turning: false,
            turn_to_selected: true,
            avatar_turn_speed: 0.0,
            avatar_rotate_threshold_slow: 60.0,
            avatar_rotate_threshold_fast: 2.0,
            automatic_fly: true,
            automatic_land: true,
            fly_after_teleport: false,
            always_show_tp_cancel: false,
            show_back_slurl: true,
            crouch_toggle: false,
            quickjump: false,
            fly_override_warned: false,
            block_click_sit: false,
            rigged_click_animesh: true,
            rigged_click_own: false,
            rigged_click_others: false,
            large_surface_protection: false,
            large_surface_prim_threshold: 75.0,
            large_surface_sculpt_threshold: 150.0,
            large_surface_frame_max: 5000.0,
            revoke_permissions: 0,
            double_click: crate::autopilot::DoubleClick::Nothing,
            double_click_scripted: true,
            follow: Default::default(),
            lookat: Default::default(),
            beams: Default::default(),
            shadow_quality: 3,
            projector_shadows: true,
            others_attached_lights: true,
            local_light_count: crate::scene::lights::MAX_LIGHTS as u32,
            projector_shadow_limit: 2,
            contact_shadows: false,
            soft_shadows: false,
            shadow_softness: SHADOW_SOFTNESS,
            shadow_intensity: SHADOW_INTENSITY,
            antialiasing: 6,
            blend_order: crate::graphics_presets::BLEND_ORDER_FULL,
            fsr_quality: 1,
            fsr_sharpness: 80,
            metalfx: false,
            metalfx_reactive: false,
            fsr_fg: false,
            metalfx_fg: false,
            render_scale_percent: 100,
            render_scale_auto: cfg!(target_os = "macos"),
            specular_aa: true,
            colored_sky_ambient: false,
            volumetric_clouds: false,
            sun_rays: false,
            sun_rays_strength: SUN_RAYS_STRENGTH_DEFAULT,
            tonemapper: 1,
            tonemap_mix: TONEMAP_MIX,
            hdr_emissive: true,
            fps_cap: true,
            fps_limit: 60,
            graphics_saved: Default::default(),
            graphics_saved_active: None,
            background_fps_cap: true,
            background_fps_limit: 15,
            background_gpu_pause: true,
            gpu_recovery: true,
            gaming_mode_leave_on_focus: true,
            low_power_fps_cap: true,
            low_power_fps_limit: 30,
            heat_fps_cap: false,
            heat_fps_limit: 30,
            max_particles: 4096,
            attached_particles: true,
            tracker_beacon: true,
            max_avatars: 16,
            ssao: 1,
            ao_method: 0,
            gtao_quality: 2,
            water_effects: WaterEffectsSettings::default(),
            screen_indirect_light: false,
            screen_indirect_intensity: SCREEN_INDIRECT_INTENSITY,
            water_reflections: 1,
            reflection_probes: 3,
            probe_count: 256,
            probe_range: 512.0,
            probe_refresh: PROBE_REFRESH_DEFAULT,
            max_complexity: 350_000,
            max_attachment_area: 1000.0,
            complexity_notice_seconds: 0,
            loading_avatars: 0,
            avatar_loading_mode: 0,
            avatar_cache: true,
            complexity_mode: 0,
            avatar_physics: true,
            avatar_physics_detail: 1.0,
            render_exceptions: Vec::new(),
            tag_complexity: true,
            tag_complexity_too_complex_only: true,
            tag_complexity_own: false,
            tag_distance: false,
            tag_distance_colors: false,
            use_display_names: true,
            show_usernames: true,
            group_titles: Default::default(),
            legacy_username_format: true,
            trim_resident: true,
            display_name_notices: true,
            mirrors: 1,
            ssr: false,
            normal_precision: NORMAL_PRECISION_AUTO,
            ray_tracing: RayTracingSettings::OFF,
            deluxe_rt_warned: false,
            rt_sun_softness: RT_SOFTNESS,
            rt_gi_probes: true,
            rt_lamp_softness: RT_SOFTNESS,
            rt_shadow_lamps: RT_SHADOW_LAMPS_MAX,
            rt_quality: RT_QUALITY_HIGH,
            // an opt-in: the Legacy Viewer sorts its blended faces, and the
            // method's targets take video memory while it is on
            anisotropy: 8,
            cache_size_mb: 20480,
            cache_location: String::new(),
            chat_log_location: String::new(),
            chat_log_accounts: None,
            chat_log_legacy_default: None,
            chat_log_account: None,
            bandwidth_kbps: aurora_net::throttle::DEFAULT_KBPS as u32,
            download_connections: DownloadConnections::Automatic,
            downloads_at_once: aurora_net::LIMITED_FETCH_SLOTS as u32,
            no_neighbour_regions: false,
            proxy: Default::default(),
            parcel_visibility: Default::default(),
            chat_island_width: 0.0,
            toolbar: Default::default(),
            toolbar_selection: None,
            legacy_toolbars: Default::default(),
            audio: AudioSettings::default(),
            media: Default::default(),
            colors: ColorSettings::default(),
            keybinds: Default::default(),
            settings_version: SETTINGS_VERSION,
            newer_file: None,
            new_profile: false,
            save_blocked: false,
            defaults_follow_reported_layout: false,
        }
    }
}

/// Automatic texture memory (MB) from the detected video memory: 70 % of
/// it, at least 1.5 GB left to the rest, never under 768 MB. Integrated
/// GPUs may use a bounded share of a separate shared heap; unknown: 1.5 GB.
pub fn auto_texture_budget(dedicated_mb: Option<u64>, shared_mb: Option<u64>, integrated: bool) -> u64 {
    if integrated && let Some(shared) = shared_mb.filter(|&mb| mb > 0) {
        let total = dedicated_mb.unwrap_or(0).saturating_add(shared);
        let legacy_target = (total.saturating_mul(7) / 10).min(total.saturating_sub(1536)).max(768);
        // Keep the auto setting conservative before the live per-heap
        // budget arrives. The runtime target applies the same cap to its
        // changing VK_EXT_memory_budget value.
        return legacy_target.min(shared / 2);
    }
    match dedicated_mb {
        Some(v) if !integrated && v >= 1024 => (v * 7 / 10).min(v.saturating_sub(1536)).max(768),
        _ if integrated => 2048,
        _ => 1536,
    }
}

/// The offline demo keeps its own settings and cache (a `demo` folder inside
/// each), so test runs never change the user's real ones.
/// `allow_overlays` of a settings file's bytes; false for anything else.
fn allow_overlays_in(file: Option<&[u8]>) -> bool {
    file.and_then(|bytes| serde_json::from_slice::<serde_json::Value>(bytes).ok())
        .and_then(|value| value.get("allow_overlays").and_then(serde_json::Value::as_bool))
        .unwrap_or(false)
}

/// `language` of a settings file's bytes ("default" for anything else),
/// and its language file when its use is chosen.
fn language_in(file: Option<&[u8]>) -> (String, Option<String>) {
    let value = file.and_then(|bytes| serde_json::from_slice::<serde_json::Value>(bytes).ok());
    let language = value
        .as_ref()
        .and_then(|value| value.get("language").and_then(serde_json::Value::as_str).map(str::to_owned))
        .unwrap_or_else(|| "default".into());
    (language, value.as_ref().and_then(language_file_in))
}

/// The language file of a parsed settings file, when its use is chosen.
fn language_file_in(value: &serde_json::Value) -> Option<String> {
    let enabled = value.get("custom_language").and_then(serde_json::Value::as_bool).unwrap_or(false);
    let file = value
        .get("custom_language_file")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default();
    crate::language_file::chosen(enabled, file).map(str::to_owned)
}

fn for_mode(dir: PathBuf) -> PathBuf {
    if std::env::var_os("AURORA_DEMO").is_some() {
        dir.join("demo")
    } else {
        dir
    }
}

/// Unit tests never read or write the user's folders: theirs are in the
/// build folder of the worktree.
fn unit_test_root() -> Option<PathBuf> {
    #[cfg(test)]
    {
        Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/unit-test-user-data"))
    }
    #[cfg(not(test))]
    {
        None
    }
}

pub fn config_dir() -> PathBuf {
    if let Some(root) = unit_test_root() {
        return root.join("config");
    }
    for_mode(default_config_root())
}

/// settings.json's writes refused, the latest one kept: tried again a
/// little later, then less and less often, and once more at exit
/// ([`save_before_exit`]). Nothing reads settings.json back during a
/// session (it is read at the start only), so what a reader sees is the
/// file as before; once a write goes through, the file holds it.
static OWED: crate::save_retry::OwedFiles = crate::save_retry::OwedFiles::new("aurora-settings-retry", "settings");

/// How long the viewer closing waits for the last try of a refused
/// settings write ([`save_before_exit`]): a flush and the 2 s a file held
/// by another program may take on Windows (atomic_file.rs), as a read waits
/// for a save (`saves::BEFORE_READ`).
const EXIT_RETRY_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

/// The viewer closing, after the save threads (`saves::wait`), whose last
/// save of the settings may have been refused and kept owed: tried once
/// more, waited for [`EXIT_RETRY_WAIT`] at most. Past it, a disk that does
/// not answer is not waited for: the viewer closes, and the try ends with
/// the process, settings.json left as it was (atomic_file.rs).
pub fn save_before_exit() {
    finish_owed(&OWED, EXIT_RETRY_WAIT);
}

/// [`save_before_exit`] for the writes kept in `owed`, waiting `timeout` at
/// most: true when its last try ended within it, or none was needed.
fn finish_owed(owed: &crate::save_retry::OwedFiles, timeout: std::time::Duration) -> bool {
    let ended = owed.finish_within(timeout);
    if !ended {
        log::warn!("settings: the last try of a refused write still runs after {timeout:?}; the viewer closes without it");
    }
    ended
}

/// The settings folder before the demo's subfolder.
pub(crate) fn default_config_root() -> PathBuf {
    directories::ProjectDirs::from("org", "Heartcore", "HeartcoreViewer")
        .map(|d| d.config_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Files of one account (LL_PATH_PER_SL_ACCOUNT): contact sets, pinned
/// groups.
pub fn account_dir(agent: &uuid::Uuid) -> PathBuf {
    accounts_dir().join(agent.to_string())
}

/// The folder that holds one folder per account id. An account id says
/// nothing of the grid: what must not cross from one grid to another (the
/// conversation transcripts) adds the grid under it.
pub fn accounts_dir() -> PathBuf {
    config_dir().join("accounts")
}

pub fn cache_dir() -> PathBuf {
    if let Some(root) = unit_test_root() {
        return root.join("cache");
    }
    // the folder chosen in the preferences, read at startup (cache_location.rs)
    if let Some(chosen) = crate::cache_location::chosen() {
        return for_mode(chosen.to_path_buf());
    }
    for_mode(default_cache_root())
}

/// The folder of the sealed asset cache (cache.rs), inside [`cache_dir`].
/// A folder of its own: the earlier versions keep files of another format
/// right in [`cache_dir`], so that one never reads the other's files.
pub const ASSET_STORE: &str = "store";

pub fn asset_cache_dir() -> PathBuf {
    cache_dir().join(ASSET_STORE)
}

pub(crate) fn default_cache_root() -> PathBuf {
    directories::ProjectDirs::from("org", "Heartcore", "HeartcoreViewer")
        .map(|d| d.cache_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("cache"))
}

/// The cache folders the viewer uses when none is chosen (before the demo's
/// subfolder): the ones a change of folder may remove.
pub fn default_cache_dirs() -> Vec<PathBuf> {
    vec![default_cache_root()]
}

/// Where the media plugins pack is installed: next to the logs, outside
/// the cache (it survives a cache clear and a new version of the viewer) and shared
/// by the offline demo and the real sessions, several hundred MB being
/// downloaded once.
pub fn media_plugins_dir() -> PathBuf {
    if let Some(root) = unit_test_root() {
        return root.join("media-plugins");
    }
    directories::ProjectDirs::from("org", "Heartcore", "HeartcoreViewer")
        .map(|d| d.data_local_dir().join("media-plugins"))
        .unwrap_or_else(|| PathBuf::from("media-plugins"))
}

/// What a settings file says of the viewer window: (its maximized state,
/// whether it gives a size).
fn saved_window_state(file: &serde_json::Value) -> (Option<bool>, bool) {
    let maximized = file.get("window_maximized").and_then(serde_json::Value::as_bool);
    let size = file.get("window_width").is_some() || file.get("window_height").is_some();
    (maximized, size)
}

/// Whether the viewer window opens maximized. The state saved at the last
/// exit when there is one: the user who restored the window keeps its size,
/// the one who left it maximized finds it maximized. Without it: maximized
/// on a first launch (no settings file, or one that says nothing of the
/// window), but not when the file gives a size and no state, a size chosen
/// by a script or a test. Never when the size is forced for the run
/// (`forced`: a capture, which needs its exact window).
pub(crate) fn window_starts_maximized(saved_maximized: Option<bool>, saved_size: bool, forced: bool) -> bool {
    !forced && saved_maximized.unwrap_or(!saved_size)
}

impl Settings {
    /// Rendering exception of an avatar: 0 none, 1 never render fully,
    /// 2 always render fully.
    pub fn render_exception(&self, id: &uuid::Uuid) -> u8 {
        let s = id.to_string();
        self.render_exceptions.iter().find(|(x, _)| *x == s).map_or(0, |(_, m)| *m)
    }

    pub fn set_render_exception(&mut self, id: uuid::Uuid, mode: u8) {
        let s = id.to_string();
        self.render_exceptions.retain(|(x, _)| *x != s);
        if (1..=2).contains(&mode) {
            self.render_exceptions.push((s, mode));
        }
    }

    pub fn render_exceptions_map(&self) -> std::collections::HashMap<uuid::Uuid, u8> {
        self.render_exceptions
            .iter()
            .filter_map(|(id, m)| Some((uuid::Uuid::parse_str(id).ok()?, *m)))
            .collect()
    }

    pub(crate) fn path() -> PathBuf {
        config_dir().join("settings.json")
    }

    pub fn load() -> Settings {
        Self::load_from(&Self::path())
    }

    /// Whether the overlays are allowed, before anything else of the viewer
    /// starts (the Vulkan layers are chosen on `main`'s first lines, before
    /// any thread): this one field of the file, no log, no thread; false
    /// when the file or the field is missing or unreadable.
    pub fn allow_overlays_at_start() -> bool {
        allow_overlays_in(std::fs::read(Self::path()).ok().as_deref())
    }

    /// One text field of the settings file as saved, read alone (no repair
    /// of the file, no log): empty when the file or the field is missing.
    pub fn saved_text(field: &str) -> String {
        std::fs::read(Self::path())
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .and_then(|v| v.get(field).and_then(|c| c.as_str()).map(str::to_owned))
            .unwrap_or_default()
    }

    /// The saved language, read the same way for the startup splash
    /// (`splash/`), which loads nothing else; "default" (the system's) when
    /// the file or the field is missing. Also the language file, when its
    /// use is chosen.
    pub fn language_at_start() -> (String, Option<String>) {
        language_in(std::fs::read(Self::path()).ok().as_deref())
    }

    fn load_from(path: &Path) -> Settings {
        Self::load_read(path, crate::atomic_file::read_published(path))
    }

    /// [`Self::load_from`] with the file as it was read. Only an absent file
    /// is a first launch: a file another program held too long (a viewer
    /// replacing it, an antivirus) gives the defaults for this session, and
    /// they are never saved over it.
    fn load_read(path: &Path, read: crate::atomic_file::Published) -> Settings {
        use crate::atomic_file::Published;
        // what the file says of the window: nothing on a first launch
        let mut saved_window = (None, false);
        let mut newer = None;
        let (file, refused) = match read {
            Published::Bytes(bytes) => (Some(bytes), None),
            Published::Absent => (None, None),
            Published::Refused(e) => (None, Some(e)),
        };
        let new_profile = file.is_none() && refused.is_none();
        let mut s = file
            .and_then(|b| {
                let Ok(value) = serde_json::from_slice::<serde_json::Value>(&b) else {
                    // rewritten with the defaults at the next save: keep it
                    log::warn!("settings.json is not readable JSON, defaults used");
                    crate::tolerant::backup(path);
                    return None;
                };
                saved_window = saved_window_state(&value);
                // Select before serde fills missing fields: default auto-replies
                // must use the saved locale too, without replacing custom text.
                let file = language_file_in(&value);
                crate::language_file::start(file.as_deref());
                crate::language_file::select(value["language"].as_str().unwrap_or("default"), file.is_some());
                let (s, from_newer) = Self::read_document(value, path)?;
                newer = from_newer;
                Some(s)
            })
            .unwrap_or_default();
        let forced = std::env::var_os("AURORA_CAPTURE").is_some();
        s.window_maximized = window_starts_maximized(saved_window.0, saved_window.1, false);
        if forced {
            s.for_this_launch(|s| s.window_maximized = window_starts_maximized(saved_window.0, saved_window.1, true));
        }
        s.new_profile = new_profile;
        s.defaults_follow_reported_layout |= new_profile;
        if let Some(e) = refused {
            log::error!("settings.json could not be read ({e}): this session uses the defaults and never writes settings.json");
            s.save_blocked = true;
        }
        s.finished(newer)
    }

    /// Reads the parsed file, leaving out only what this build does not
    /// understand; for a newer build's file, also what to keep of it on save.
    fn read_document(value: serde_json::Value, path: &Path) -> Option<(Settings, Option<(serde_json::Value, Vec<String>)>)> {
        let version = value["settings_version"].as_u64().unwrap_or(0);
        let Some(read) = crate::tolerant::from_value::<Settings>(value.clone(), "settings.json") else {
            crate::tolerant::backup(path);
            return None;
        };
        let mut newer = None;
        if version > SETTINGS_VERSION as u64 {
            // No migration runs backwards: `sanitized` only migrates older
            // versions, and the newer number is written back.
            log::info!(
                "settings.json comes from a newer Heartcore (version {version}, this build {SETTINGS_VERSION}): \
                 read without migration, its unknown values kept on save"
            );
            let mut kept: Vec<String> = read.dropped.iter().map(|p| crate::tolerant::top_key(p).to_owned()).collect();
            kept.push("settings_version".into());
            kept.sort();
            kept.dedup();
            newer = Some((value, kept));
        }
        if read.repaired() || newer.is_some() {
            crate::tolerant::backup(path);
        }
        Some((read.value, newer))
    }

    /// Migrated and bounded, remembering a newer build's file to save over.
    fn finished(self, newer: Option<(serde_json::Value, Vec<String>)>) -> Settings {
        let mut s = self.sanitized();
        // the old 2FA value belongs to the account the file names, until a
        // file written since says which one
        s.mfa_hash_for = match s.mfa_hash.is_empty() {
            true => None,
            false => s
                .mfa_hash_for
                .take()
                .or_else(|| Some((s.login_uri(), s.username.trim().to_lowercase()))),
        };
        if let Some((theirs, kept)) = newer
            && let Ok(loaded) = serde_json::to_value(&s)
        {
            s.newer_file = Some(std::sync::Arc::new(NewerFile { theirs, loaded, kept }));
        }
        s
    }

    /// The night sky's place, latitude and longitude agree (a preset gives
    /// its own, Custom keeps the ones typed), within range; the stars'
    /// brightness within 0.5 to 4, the Milky Way's within 0 to 2.
    pub(crate) fn sync_night_sky(&mut self) {
        use crate::world::night_sky::{DEFAULT_GAIN, DEFAULT_MILKY_WAY, GAIN_RANGE, LATITUDE, LONGITUDE, MILKY_WAY_RANGE, within};
        self.night_sky_latitude = match self.night_sky_place.latitude() {
            Some(latitude) => latitude,
            None if self.night_sky_latitude.is_finite() => self.night_sky_latitude.clamp(-90.0, 90.0),
            None => LATITUDE as f32,
        };
        self.night_sky_longitude = match self.night_sky_place.longitude() {
            Some(longitude) => longitude,
            None if self.night_sky_longitude.is_finite() => self.night_sky_longitude.clamp(-180.0, 180.0),
            None => LONGITUDE as f32,
        };
        self.night_sky_gain = within(self.night_sky_gain, GAIN_RANGE, DEFAULT_GAIN);
        self.night_sky_milky_way = within(self.night_sky_milky_way, MILKY_WAY_RANGE, DEFAULT_MILKY_WAY);
    }

    /// The radius of the planet the world is drawn on (m), None while the
    /// curvature is off (FrameParams::curvature).
    pub(crate) fn planet_radius(&self) -> Option<f32> {
        self.planet_curvature.then_some(self.planet_radius_km * 1000.0)
    }

    pub(crate) fn sanitized(mut self) -> Settings {
        if self
            .graphics_saved_active
            .as_ref()
            .is_some_and(|name| !self.graphics_saved.contains_key(name))
        {
            self.graphics_saved_active = None;
        }
        // the shutter's switch of the interface sounds became the photos'
        // own ("Quiet photos"): a shutter turned off there stays off
        if self.audio.ui.play.remove("Snapshot") == Some(false) {
            self.snapshot.sound = false;
        }
        self.sync_night_sky();
        self.keybinds = std::mem::take(&mut self.keybinds).sanitized();
        self.lookat = self.lookat.sanitized();
        self.group_snooze_minutes = self.group_snooze_minutes.min(GROUP_SNOOZE_MAX_MINUTES);
        self.camera = std::mem::take(&mut self.camera).sanitized();
        crate::camera::presets::sanitize(&mut self.camera_shots);
        self.camera_views.sanitize();
        self.fps_limit = self.fps_limit.clamp(10, 500);
        self.mute_list_limit = crate::world::mutes::clamp_limit(self.mute_list_limit);
        self.background_fps_limit = self.background_fps_limit.clamp(1, 120);
        for limit in [&mut self.low_power_fps_limit, &mut self.heat_fps_limit] {
            *limit = (*limit).clamp(crate::power_saving::LIMIT_MIN, crate::power_saving::LIMIT_MAX);
        }
        // the Legacy Viewer's sliders: 0 to 10 s
        for (secs, default) in [(&mut self.audio.music_fade_in, 3.0), (&mut self.audio.music_fade_out, 2.0)] {
            *secs = if secs.is_finite() { secs.clamp(0.0, 10.0) } else { default };
        }
        if !self.audio.enabled[VOICE_CHANNEL] {
            // this box used to switch a mixer channel of its own, leaving
            // voice connected and the microphone open: whoever unticked it
            // wanted voice off. Repaired at every load, not once by version:
            // no control ticks this channel back on, and an earlier build
            // sharing the file can still write it
            self.audio.enabled[VOICE_CHANNEL] = true;
            self.audio.voice_enabled = false;
        }
        if self.settings_version < 59 {
            // Heartcore's reds: every earlier file wrote Aurora's violets
            // for these colours; one chosen since stays
            self.colors.redden();
            // the interface is locked by default (the human's request,
            // 2026-12-25): every earlier file wrote the former "off", which
            // cannot be told from a choice, so it locks once
            for toolbar in self.toolbar.iter_mut().chain(self.legacy_toolbars.values_mut()) {
                toolbar.locked = true;
            }
        }
        if !self.audio.mic_gain.is_finite() {
            self.audio.mic_gain = 1.0;
        }
        self.audio.mic_gain = self.audio.mic_gain.clamp(0.0, 2.0);
        self.audio.doppler = if self.audio.doppler.is_finite() {
            self.audio.doppler.clamp(0.0, 2.0)
        } else {
            1.0
        };
        self.time_of_day = self.time_of_day.min(crate::world::env::TIME_OF_DAY_PRESETS);
        self.env_manual_transition = if self.env_manual_transition.is_finite() {
            self.env_manual_transition.clamp(0.0, 60.0)
        } else {
            0.0
        };
        self.settings_version = SETTINGS_VERSION;
        self.max_particles = self.max_particles.min(8192);
        self.max_avatars = self.max_avatars.clamp(1, 100);
        self.autotune.sanitize();
        self.local_light_count = self.local_light_count.min(crate::scene::lights::MAX_LIGHTS as u32);
        self.complexity_mode = self.complexity_mode.min(2);
        self.avatar_physics_detail = if self.avatar_physics_detail.is_finite() {
            self.avatar_physics_detail.clamp(0.0, 1.0)
        } else {
            1.0
        };
        self.loading_avatars = self.loading_avatars.min(2);
        if self.avatar_loading_mode > 2 {
            self.avatar_loading_mode = 0;
        }
        self.complexity_notice_seconds = self.complexity_notice_seconds.min(60);
        self.max_attachment_area = if self.max_attachment_area.is_finite() {
            self.max_attachment_area.clamp(0.0, 100_000.0)
        } else {
            1000.0
        };
        self.render_exceptions
            .retain(|(id, m)| uuid::Uuid::parse_str(id).is_ok() && (1..=2).contains(m));
        self.ssao = self.ssao.min(2);
        self.ao_method = self.ao_method.min(1);
        self.gtao_quality = self.gtao_quality.min(3);
        if self.normal_precision > NORMAL_PRECISION_HIGH {
            self.normal_precision = NORMAL_PRECISION_AUTO;
        }
        self.water_reflections = self.water_reflections.min(4);
        self.mirrors = self.mirrors.min(4);
        self.anisotropy = match self.anisotropy {
            0 | 1 => 1,
            2 | 3 => 2,
            4..=7 => 4,
            8..=15 => 8,
            _ => 16,
        };
        self.max_texture_resolution = max_texture_resolution_choice(self.max_texture_resolution);
        if self.adaptive_texture_loading > 2 {
            self.adaptive_texture_loading = 0;
        }
        self.cache_size_mb = self.cache_size_mb.clamp(512, 65536);
        self.bandwidth_kbps = self.bandwidth_kbps.clamp(50, aurora_net::throttle::MAX_SETTING_KBPS as u32);
        let at_once = aurora_net::CUSTOM_FETCH_SLOTS;
        self.downloads_at_once = self.downloads_at_once.clamp(*at_once.start() as u32, *at_once.end() as u32);
        if !self.chat_island_width.is_finite() || self.chat_island_width < 0.0 {
            self.chat_island_width = 0.0;
        }
        self.draw_distance = self.draw_distance.clamp(DRAW_DISTANCE_MIN, DRAW_DISTANCE_MAX);
        self.draw_distance_stepping_interval = self.draw_distance_stepping_interval.clamp(5, 30);
        if let Some(toolbar) = &mut self.toolbar {
            toolbar.sanitize();
        }
        for toolbar in self.legacy_toolbars.values_mut() {
            toolbar.sanitize();
        }
        self.snapshot.sanitize();
        // the world filters keep the photo stack's rules (8 looks at most,
        // strengths up to 100): a longer or edited file would otherwise
        // show "10 of 8", and a card opened would clamp its strength and
        // switch the world filters on with no edit
        self.dof.sanitize();
        self.motion_blur.sanitize();
        self.exposure = self.exposure.clamp(0.25, 4.0);
        self.screen_indirect_intensity = if self.screen_indirect_intensity.is_finite() {
            self.screen_indirect_intensity.clamp(0.0, 4.0)
        } else {
            SCREEN_INDIRECT_INTENSITY
        };
        self.shadow_softness = if self.shadow_softness.is_finite() {
            self.shadow_softness.clamp(0.0, SHADOW_SOFTNESS_MAX)
        } else {
            SHADOW_SOFTNESS
        };
        self.shadow_intensity = if self.shadow_intensity.is_finite() {
            self.shadow_intensity.clamp(0.0, 1.0)
        } else {
            SHADOW_INTENSITY
        };
        self.sharpen = if self.sharpen.is_finite() {
            self.sharpen.clamp(0.0, 1.0)
        } else {
            0.4
        };
        self.bloom_strength = if self.bloom_strength.is_finite() {
            self.bloom_strength.clamp(0.05, 1.0)
        } else {
            BLOOM_STRENGTH
        };
        self.planet_radius_km = if self.planet_radius_km.is_finite() {
            self.planet_radius_km
                .clamp(*PLANET_RADIUS_KM_RANGE.start(), *PLANET_RADIUS_KM_RANGE.end())
        } else {
            PLANET_RADIUS_KM
        };
        self.lod_factor = self.lod_factor.clamp(0.5, 4.0);
        self.lod_worn_distance = if self.lod_worn_distance.is_finite() {
            let bounds = crate::scene::WORN_NEAR_BOUNDS;
            self.lod_worn_distance.clamp(*bounds.start(), *bounds.end())
        } else {
            crate::scene::WORN_NEAR
        };
        let area = |v: f32, default: f32| if v.is_finite() { v.clamp(0.0, 1.0e6) } else { default };
        self.large_surface_prim_threshold = area(self.large_surface_prim_threshold, 75.0);
        self.large_surface_sculpt_threshold = area(self.large_surface_sculpt_threshold, 150.0);
        self.large_surface_frame_max = area(self.large_surface_frame_max, 5000.0);
        self.revoke_permissions = self.revoke_permissions.min(3);
        self.avatar_turn_speed = if self.avatar_turn_speed.is_finite() {
            self.avatar_turn_speed.clamp(0.0, 100.0)
        } else {
            0.0
        };
        self.avatar_rotate_threshold_slow = if self.avatar_rotate_threshold_slow.is_finite() {
            self.avatar_rotate_threshold_slow.clamp(0.0, 180.0)
        } else {
            60.0
        };
        self.avatar_rotate_threshold_fast = if self.avatar_rotate_threshold_fast.is_finite() {
            self.avatar_rotate_threshold_fast.clamp(0.0, 180.0)
        } else {
            2.0
        };
        // the ranges of the Legacy Viewer's Build preferences
        let b = &mut self.build;
        b.new_prim_transparency = if b.new_prim_transparency.is_finite() {
            b.new_prim_transparency.clamp(0.0, 100.0)
        } else {
            0.0
        };
        b.new_prim_glow = if b.new_prim_glow.is_finite() {
            b.new_prim_glow.clamp(0.0, 1.0)
        } else {
            0.0
        };
        b.new_prim_shiny = b.new_prim_shiny.min(3);
        // unclamped in the Legacy Viewer, whose Phototools go to 8
        self.tree_lod_factor = if self.tree_lod_factor.is_finite() {
            self.tree_lod_factor.clamp(0.0, 8.0)
        } else {
            0.5
        };
        self.ui_scale = if self.ui_scale.is_finite() {
            self.ui_scale.clamp(0.75, 2.0)
        } else {
            1.0
        };
        self.bar_scale = if self.bar_scale.is_finite() {
            self.bar_scale.clamp(0.75, 2.0)
        } else {
            self.ui_scale
        };
        self.pointer.size = self.pointer.size.clamp(16, 64);
        self.pointer.touch_size = self.pointer.touch_size.clamp(16, 64);
        self.mouse_sensitivity = self.mouse_sensitivity.clamp(0.1, 5.0);
        self.texture_budget_mb = self.texture_budget_mb.clamp(256, 32768);
        self.font_scale = self.font_scale.clamp(FONT_SCALE_MIN, FONT_SCALE_MAX);
        self.chat_font_scale = if self.chat_font_scale.is_finite() {
            self.chat_font_scale.clamp(FONT_SCALE_MIN, FONT_SCALE_MAX)
        } else {
            1.0
        };
        self.hover_tips.delay = if self.hover_tips.delay.is_finite() {
            self.hover_tips.delay.clamp(0.0, MAX_HOVER_TIP_DELAY)
        } else {
            HoverTips::default().delay
        };
        self.shadow_quality = self.shadow_quality.min(4);
        self.projector_shadow_limit = self
            .projector_shadow_limit
            .clamp(1, aurora_render::projector_shadows::MAX_PROJECTOR_SHADOWS as u8);
        self.antialiasing = self.antialiasing.min(7);
        if self.blend_order > crate::graphics_presets::BLEND_ORDER_STOCHASTIC {
            self.blend_order = crate::graphics_presets::BLEND_ORDER_FULL;
        }
        self.fsr_quality = self.fsr_quality.min(4);
        self.fsr_sharpness = self.fsr_sharpness.min(100);
        self.render_scale_percent = self.render_scale_percent.clamp(50, 100);
        self.reflection_probes = self.reflection_probes.min(3);
        self.probe_count = self.probe_count.clamp(8, 256);
        self.probe_range = if self.probe_range.is_finite() {
            self.probe_range.clamp(PROBE_RANGE_MIN, DRAW_DISTANCE_MAX)
        } else {
            512.0
        };
        self.probe_refresh = self.probe_refresh.clamp(PROBE_REFRESH_MIN, PROBE_REFRESH_MAX);
        self.tonemapper = self.tonemapper.min(1);
        self.tonemap_mix = if self.tonemap_mix.is_finite() {
            self.tonemap_mix.clamp(0.0, 1.0)
        } else {
            TONEMAP_MIX
        };
        self.chat_toast_seconds = self.chat_toast_seconds.clamp(0.0, 60.0);
        self.chat_console_max_lines = self.chat_console_max_lines.min(50);
        self.chat_bubble_opacity = if self.chat_bubble_opacity.is_finite() {
            self.chat_bubble_opacity.clamp(0.0, 1.0)
        } else {
            0.5
        };
        // the ranges of the Legacy Viewer's spinners (panel_preferences_UI.xml)
        let finite = |v: f32, lo: f32, hi: f32, default: f32| if v.is_finite() { v.clamp(lo, hi) } else { default };
        self.floating_text_fade_distance = finite(self.floating_text_fade_distance, 0.0, 64.0, 8.0);
        self.floating_text_fade_range = finite(self.floating_text_fade_range, 0.25, 32.0, 4.0);
        self.floating_text_background_opacity = finite(self.floating_text_background_opacity, 0.0, 1.0, 0.75);
        for opacity in [
            &mut self.window_opacity_active,
            &mut self.window_opacity_inactive,
            &mut self.conversations_opacity,
            &mut self.bar_opacity,
            &mut self.menu_opacity,
        ] {
            *opacity = if opacity.is_finite() { opacity.clamp(0.0, 1.0) } else { 1.0 };
        }
        for (opacity, default) in [
            (&mut self.console_opacity, crate::ui::surface_opacity::CONSOLE),
            (&mut self.minimap_opacity, crate::ui::surface_opacity::MINIMAP),
        ] {
            *opacity = if opacity.is_finite() { opacity.clamp(0.0, 1.0) } else { default };
        }
        self.im_toast_seconds = self.im_toast_seconds.clamp(3.0, 60.0);
        self.conversation_options.sanitize();
        self.toast_gap = toast_gap(self.toast_gap);
        if !self.notification_width.is_finite() || self.notification_width < 0.0 {
            self.notification_width = 0.0;
        }
        self.name_tag_distance = self.name_tag_distance.clamp(0.0, 128.0);
        self.name_tag_show_seconds = if self.name_tag_show_seconds.is_finite() {
            self.name_tag_show_seconds.clamp(1.0, 60.0)
        } else {
            10.0
        };
        self
    }

    /// Resolves the bars of a profile that has none yet, once, after login:
    /// the layout the account had in the earlier per-account form, or the
    /// default one. Each account then keeps its own (interface_account.rs,
    /// human request, 2026-12-03), starting from the ones in place.
    pub fn migrate_toolbar(&mut self, account: uuid::Uuid) -> bool {
        let mut changed = false;
        if self.toolbar.is_none() {
            let earlier = self.legacy_toolbars.remove(&account);
            self.toolbar = Some(earlier.unwrap_or_else(crate::ui::toolbar::ToolbarSettings::first));
            changed = true;
        }
        if let Some(toolbar) = &mut self.toolbar {
            changed |= toolbar.migrate_build_icons();
        }
        if !self.legacy_toolbars.is_empty() {
            self.legacy_toolbars.clear();
            changed = true;
        }
        changed
    }

    /// Back to the defaults ("Reset everything"), keeping the account and
    /// grid used to log in, the start location and the window size.
    pub fn reset_keeping_account(&mut self) {
        self.reset_keeping_account_holding(crate::cache_location::scripted_hold());
    }

    /// `reset_keeping_account`, with the demo's scripted cache folder `hold`
    /// (`None`: none): the scenario's own choice stays, so that a save still
    /// writes the folder the file held at the launch (`ScriptedHold`) and not
    /// the default one; a folder picked by hand goes back to the default.
    pub(crate) fn reset_keeping_account_holding(&mut self, hold: Option<&crate::cache_location::ScriptedHold>) {
        // (what the reset keeps stays held for the test variables)
        self.choose(|s| s.reset_keeping_account_now(hold));
    }

    fn reset_keeping_account_now(&mut self, hold: Option<&crate::cache_location::ScriptedHold>) {
        let responses = self.autoresponse_binding();
        let mut old = std::mem::take(self);
        let cache_location = if hold.is_some_and(|hold| hold.holds(&old.cache_location)) {
            std::mem::take(&mut old.cache_location)
        } else {
            String::new()
        };
        // the account logged in keeps its file, which takes the default bars
        let interface = old.interface_account.take();
        *self = Settings {
            username: old.username,
            remember_username: old.remember_username,
            last_login: old.last_login,
            grid: old.grid,
            start_location: old.start_location,
            start_region: old.start_region,
            window_width: old.window_width,
            window_height: old.window_height,
            window_x: old.window_x,
            window_y: old.window_y,
            window_maximized: old.window_maximized,
            window_fullscreen: old.window_fullscreen,
            // a newer build's own values are not this build's to reset
            newer_file: old.newer_file,
            // a file this session could not read is not this session's to
            // reset either: what it held was never loaded
            save_blocked: old.save_blocked,
            // Named profiles are user content, like separate preset files.
            graphics_saved: old.graphics_saved,
            // Reset this avatar's hover and transcript folder options while keeping other accounts.
            hover_height_accounts: old.hover_height_accounts,
            hover_height_account: old.hover_height_account,
            autoresponse_imported: old.autoresponse_imported,
            chat_log_accounts: old.chat_log_accounts,
            chat_log_account: old.chat_log_account,
            chat_log_legacy_default: old.chat_log_legacy_default,
            cache_location,
            ..Settings::default()
        };
        // the account logged in keeps its file, its responses and the shared
        // ones back to the defaults; the other accounts keep theirs
        if let Some((file, _)) = responses {
            self.bind_autoresponse(file, Default::default(), Default::default());
        }
        self.interface_account = interface;
    }

    /// The settings as they are now, written by a save thread (saves.rs):
    /// the frame thread does not wait for the disk, and a save not started
    /// yet is replaced by the newer one.
    pub fn save(&self) {
        self.save_autoresponse_account();
        let copy = self.to_saved();
        copy.save_interface_account();
        let path = Self::path();
        crate::saves::replace(path.clone(), move || {
            copy.write_owed(&OWED, &path);
        });
    }

    /// [`save`](Self::save), in turn on the file's save queue and never
    /// dropped by a newer save, then `then` once the settings are on the
    /// disk; never when their write was refused (kept owed, tried again
    /// later), so that what `then` would let go of stays (safe_graphics.rs:
    /// the settings kept aside go once the ones they gave back are saved).
    pub fn save_then(&self, then: impl FnOnce() + Send + 'static) {
        self.save_autoresponse_account();
        let copy = self.to_saved();
        copy.save_interface_account();
        copy.write_in_turn(&OWED, Self::path(), then);
    }

    /// `self`, a copy from `to_saved`, written to `path` by
    /// [`save_then`](Self::save_then)'s rule, a refused write kept in `owed`.
    pub(crate) fn write_in_turn(self, owed: &'static crate::save_retry::OwedFiles, path: PathBuf, then: impl FnOnce() + Send + 'static) {
        crate::saves::in_turn(path.clone(), move || {
            if self.write_owed(owed, &path) {
                then();
            }
        });
    }

    /// What is written to the file: the user's own graphics values while
    /// the photo quality raises them, their own settings where a test
    /// variable of this launch holds others, no user name unless remembered.
    pub(crate) fn to_saved(&self) -> Settings {
        self.to_saved_holding(crate::cache_location::scripted_hold())
    }

    /// `to_saved`, with the demo's scripted cache folder `hold` (`None`: none).
    pub(crate) fn to_saved_holding(&self, hold: Option<&crate::cache_location::ScriptedHold>) -> Settings {
        let mut copy = self.clone();
        copy.remember_hover_account();
        copy.shared_autoresponse();
        copy.remember_chat_log_account();
        copy.end_passing_holds();
        // the demo's scripted cache folder is never written (cache_location.rs)
        if let Some(hold) = hold {
            copy.cache_location = hold.saved(&copy.cache_location).to_owned();
        }
        // the values the test variables hold: the user's (last, the others
        // above giving back what they found, a variable's too)
        copy.test_hold = None;
        if let Some(hold) = &self.test_hold {
            hold.restore(&mut copy);
        }
        if !copy.remember_username {
            copy.username.clear();
            copy.last_login = None;
        }
        copy
    }

    /// The values the viewer holds for a while (a photo's quality, the draw
    /// distance steps, Autotune) given back, and the holds let go of: for a
    /// copy.
    fn end_passing_holds(&mut self) {
        if let Some(mut held) = self.photo_held.take() {
            // a setting changed since the last frame is the user's too
            held.sync(self);
            held.restore(self);
        }
        // the draw distance being stepped: the user's
        if let Some(steps) = self.draw_stepping.take() {
            self.draw_distance = steps.user;
        }
        // the values Autotune holds: the user's (after the two above, whose
        // own values the hold leaves alone)
        if let Some(hold) = self.autotune_hold.take() {
            hold.restore(self);
        }
    }

    #[cfg(test)]
    fn save_to(&self, path: &Path) {
        self.to_saved().write_saved(path);
    }

    /// `self` as the file holds it: with the old single-account 2FA value
    /// (`mfa_hash`) while it waits for the credential store to take it
    /// (`LoginForm::migrate_legacy_mfa`), so that an exit meanwhile does not
    /// lose it. Only the file: a backup, the settings list and every other
    /// copy of the settings leave it out (`skip_serializing`).
    fn file_value(&self) -> serde_json::Result<serde_json::Value> {
        let mut value = serde_json::to_value(self)?;
        if !self.mfa_hash.is_empty()
            && let serde_json::Value::Object(map) = &mut value
        {
            map.insert("mfa_hash".to_owned(), serde_json::Value::String(self.mfa_hash.clone()));
            if let Some(account) = &self.mfa_hash_for {
                map.insert("mfa_hash_for".to_owned(), serde_json::to_value(account)?);
            }
        }
        Ok(value)
    }

    /// The old 2FA value is `key`'s: only that account's store entry takes
    /// it, and only that account's login or forgetting drops it.
    pub fn legacy_mfa_for(&self, key: &(String, String)) -> bool {
        !self.mfa_hash.is_empty() && self.mfa_hash_for.as_ref() == Some(key)
    }

    /// The old 2FA value goes: the store has it, or its account forgot it.
    pub fn clear_legacy_mfa(&mut self) {
        self.mfa_hash.clear();
        self.mfa_hash_for = None;
    }

    /// Write `self`, a copy from `to_saved`, as the file at `path`, once.
    #[cfg(test)]
    fn write_saved(&self, path: &Path) {
        if let Some(bytes) = self.saved_bytes()
            && let Err(e) = crate::atomic_file::write(path, &bytes)
        {
            log::warn!("cannot save settings: {e}");
        }
    }

    /// Write `self`, a copy from `to_saved`, as the file at `path` (its
    /// folder made if needed); a write refused (a full disk, a folder that
    /// refuses writes, a file held by another program) keeps these bytes
    /// owed in `owed`, tried again later and once more at exit
    /// (`save_retry::OwedFiles`, [`save_before_exit`]). A newer save that
    /// goes through drops them, so an older state never lands after it.
    /// The Second Life viewer logs a settings file it cannot open and keeps
    /// nothing to write again (LLControlGroup::saveToFile,
    /// indra/llxml/llcontrol.cpp): Aurora's own, as for the other files of
    /// `save_retry`.
    /// Whether the file was written now.
    fn write_owed(&self, owed: &'static crate::save_retry::OwedFiles, path: &Path) -> bool {
        let Some(bytes) = self.saved_bytes() else {
            return false;
        };
        match owed.write(path, bytes) {
            Ok(()) => true,
            Err(e) => {
                log::warn!("cannot save settings ({e}): kept, tried again later");
                false
            }
        }
    }

    /// The bytes of the file `self` (a copy from `to_saved`) is written as;
    /// `None` when nothing is to be written (logged).
    fn saved_bytes(&self) -> Option<Vec<u8>> {
        if self.save_blocked {
            static TOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !TOLD.swap(true, std::sync::atomic::Ordering::Relaxed) {
                log::warn!("settings not saved: settings.json was unreadable at start");
            }
            return None;
        }
        // Over a newer build's file, write ours over theirs: what this build
        // does not know, and what it could not read and left unchanged, stay.
        let bytes = match &self.newer_file {
            Some(newer) => self
                .file_value()
                .map(|ours| crate::tolerant::merge_over_newer(&newer.theirs, ours, &newer.loaded, &newer.kept))
                .and_then(|merged| serde_json::to_vec_pretty(&merged)),
            None if self.mfa_hash.is_empty() => serde_json::to_vec_pretty(self),
            None => self.file_value().and_then(|value| serde_json::to_vec_pretty(&value)),
        };
        bytes.map_err(|e| log::warn!("cannot serialize settings: {e}")).ok()
    }

    pub fn login_uri(&self) -> String {
        self.grid.login_uri().to_owned()
    }

    /// The account the login fields name, as `login_accounts::Account::key`
    /// writes it: (login URI, lowercase user name).
    pub fn login_key(&self) -> (String, String) {
        (self.login_uri(), self.username.trim().to_lowercase())
    }

    /// Texture memory budget (MB): the manual value, or in automatic mode a
    /// share of the detected video memory (as Firestorm's unlimited VRAM
    /// mode: leave room for render targets, geometry and other programs).
    pub fn texture_budget(&self, dedicated_mb: Option<u64>, shared_mb: Option<u64>, integrated: bool) -> u64 {
        if !self.texture_budget_auto {
            return self.texture_budget_mb as u64;
        }
        auto_texture_budget(dedicated_mb, shared_mb, integrated)
    }

    /// (resolution, distance) for the shadow quality step.
    pub fn shadow_params(&self) -> (u32, f32) {
        Self::shadow_params_of(self.shadow_quality)
    }

    /// (resolution, distance) of a shadow quality step.
    pub fn shadow_params_of(quality: u8) -> (u32, f32) {
        match quality {
            0 => (0, 0.0),
            1 => (1024, 48.0),
            2 => (2048, 96.0),
            3 => (2048, 192.0),
            _ => (4096, 256.0),
        }
    }

    /// The distance under which what an avatar wears is drawn as uploaded
    /// (`Scene::worn_near`): none when the close-up is not kept.
    pub fn lod_worn_near(&self) -> Option<f32> {
        self.lod_worn_original.then_some(self.lod_worn_distance)
    }

    /// The large surface protection the scene applies.
    pub fn surface_protection(&self) -> crate::scene::surface_area::Protection {
        crate::scene::surface_area::Protection {
            on: self.large_surface_protection,
            volume_threshold: self.large_surface_prim_threshold,
            sculpt_threshold: self.large_surface_sculpt_threshold,
            frame_max: self.large_surface_frame_max,
        }
    }

    /// The rigged meshes a left click acts on (scene/drawn.rs).
    pub fn rigged_clicks(&self) -> crate::scene::drawn::RiggedClicks {
        crate::scene::drawn::RiggedClicks {
            animesh: self.rigged_click_animesh,
            own: self.rigged_click_own,
            others: self.rigged_click_others,
        }
    }

    /// The ray tracing quality's lamps (aurora-render `LampQuality`), Low,
    /// Medium then High.
    pub fn rt_lamp_quality(level: u8) -> aurora_render::LampQuality {
        use aurora_render::LampQuality;
        [LampQuality::LOW, LampQuality::MEDIUM, LampQuality::HIGH][usize::from(level.min(RT_QUALITY_HIGH))]
    }

    /// What the traced effects are asked for: the softness and the lamps of
    /// Preferences, and the ray tracing quality's samples (its lamps' count
    /// is the slider's, which choosing a quality moves:
    /// ui/options/pages/graphics.rs `ray_tracing`). AURORA_RT_GI_QUALITY
    /// sets the indirect light's alone for a launch, AURORA_RT_SUN_SOFTNESS
    /// the sun's softness (docs/TESTING.md).
    fn rt_tuning(&self) -> aurora_render::RtTuning {
        let level = self.rt_quality.min(RT_QUALITY_HIGH);
        let base = aurora_render::RtTuning {
            sun_softness: aurora_render::RtTuning::sun_softness_from_env()
                .unwrap_or(self.rt_sun_softness)
                .clamp(0.0, RT_SOFTNESS_MAX),
            lamp_softness: self.rt_lamp_softness.clamp(0.0, RT_SOFTNESS_MAX),
            projectors: self.projector_shadows,
            probes: self.rt_gi_probes,
            ..aurora_render::RtTuning::default()
        };
        let gi = aurora_render::RtTuning::gi_quality_from_env().unwrap_or(usize::from(level));
        aurora_render::RtTuning {
            lamps: u32::from(self.rt_shadow_lamps.clamp(1, RT_SHADOW_LAMPS_MAX)),
            ..Self::rt_lamp_quality(level).apply(base).with_gi_quality(gi)
        }
    }

    /// "Reflection precision" as the renderer takes it.
    fn normal_precision(&self) -> aurora_render::NormalPrecision {
        match self.normal_precision {
            NORMAL_PRECISION_STANDARD => aurora_render::NormalPrecision::Standard,
            NORMAL_PRECISION_HIGH => aurora_render::NormalPrecision::High,
            _ => aurora_render::NormalPrecision::Auto,
        }
    }

    /// Whether the reflections, once on, keep their normals in 16 bits
    /// (aurora-render `NormalPrecision::high`), for the photo quality's
    /// memory estimate: Automatic counts the ray-traced reflections where
    /// they are asked, whatever the graphics card traces.
    pub fn normals_high(&self) -> bool {
        let traced = self.shadow_quality > 0 && self.ray_tracing.enabled && self.ray_tracing.reflections;
        self.normal_precision().high(true, traced)
    }

    /// What the window's presentation follows: vsync and direct presentation.
    pub fn presentation(&self) -> aurora_render::present::Presentation {
        aurora_render::present::Presentation {
            vsync: self.vsync,
            direct: self.direct_present,
        }
    }

    pub fn render_settings(&self) -> aurora_render::RenderSettings {
        use aurora_render::{AntiAliasing, AoMethod, FsrQuality, Tonemapper};
        let mut water_effects = self.water_effects.render();
        water_effects.particle_budget = self.max_particles;
        aurora_render::RenderSettings {
            render_scale_percent: self.render_scale_percent.clamp(50, 100),
            water_effects,
            aa: match self.antialiasing {
                0 => AntiAliasing::None,
                1 => AntiAliasing::Fxaa,
                2 => AntiAliasing::Msaa(2),
                3 => AntiAliasing::Msaa(4),
                4 => AntiAliasing::Msaa(8),
                5 => AntiAliasing::Taa,
                7 => AntiAliasing::Fsr(match self.fsr_quality {
                    0 => FsrQuality::NativeAa,
                    1 => FsrQuality::Quality,
                    2 => FsrQuality::Balanced,
                    3 => FsrQuality::Performance,
                    _ => FsrQuality::UltraPerformance,
                }),
                _ => AntiAliasing::Smaa,
            },
            fsr_sharpness: (self.fsr_sharpness > 0).then(|| self.fsr_sharpness.min(100) as f32 / 100.0),
            metalfx: self.metalfx,
            metalfx_reactive: self.metalfx_reactive,
            fsr_fg: self.fsr_fg,
            metalfx_fg: self.metalfx_fg,
            tonemapper: if self.tonemapper == 1 {
                Tonemapper::Aces
            } else {
                Tonemapper::KhronosNeutral
            },
            hdr: self.hdr_emissive,
            shadow_resolution: self.shadow_params().0,
            projector_shadow_limit: if self.projector_shadows { self.projector_shadow_limit } else { 0 },
            ssao: self.ssao,
            ao_method: if self.ao_method == 1 {
                AoMethod::Gtao {
                    quality: self.gtao_quality,
                }
            } else {
                AoMethod::Legacy
            },
            screen_indirect: self.ao_method == 1 && self.screen_indirect_light,
            screen_indirect_intensity: self.screen_indirect_intensity,
            contact_shadows: self.contact_shadows,
            soft_shadows: self.soft_shadows,
            specular_aa: self.specular_aa,
            water_reflection_scale: Self::reflection_scale(self.water_reflections),
            mirror_scale: Self::reflection_scale(self.mirrors),
            probe_slots: self.probe_count.clamp(8, 256),
            ssr: self.ssr,
            normal_precision: self.normal_precision(),
            ray_tracing: self.ray_tracing.render(),
            rt_tuning: self.rt_tuning(),
            anisotropy: self.anisotropy,
            occlusion: self.occlusion_culling,
            // the stochastic choice of the order of the blended faces
            oit: self.blend_order == crate::graphics_presets::BLEND_ORDER_STOCHASTIC,
            // the photo window's (`snapshot::light::render_settings`)
            photo_paths: false,
        }
    }

    /// Fraction of the screen resolution for a reflection quality step.
    pub fn reflection_scale(step: u8) -> f32 {
        match step {
            0 => 0.0,
            1 => 0.25,
            2 => 0.5,
            3 => 0.75,
            _ => 1.0,
        }
    }
}

/// How the minimap displays avatar names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum MiniAvatarNameFormat {
    Display,
    Legacy,
    #[default]
    DisplayAndLegacy,
    LegacyAndDisplay,
}

/// Mini-map (LLNetMap) and world map (LLFloaterWorldMap) options, with the
/// Firestorm defaults.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct MapSettings {
    /// MiniMapScale: pixels per region, 32..4096.
    pub mini_scale: f32,
    /// Avatar name format in minimap tooltips and avatar menus.
    pub mini_avatar_name_format: MiniAvatarNameFormat,
    /// MiniMapRotate: camera direction at the top (else north).
    pub mini_rotate: bool,
    /// MiniMapObjects.
    pub mini_objects: bool,
    /// FSNetMapPhysical / FSNetMapScripted / FSNetMapTempOnRez.
    pub mini_physical: bool,
    pub mini_scripted: bool,
    pub mini_temp_on_rez: bool,
    /// MiniMapShowPropertyLines / MiniMapForSaleParcels.
    pub mini_property_lines: bool,
    pub mini_for_sale: bool,
    /// MiniMapCollisionParcels: parcels we may not enter, filled in red.
    pub mini_collision: bool,
    /// MiniMapAutoCenter.
    pub mini_auto_center: bool,
    /// The mini-map window can neither be moved nor resized, and a plain
    /// drag pans the map (not in the Legacy Viewer, where only Shift + drag
    /// pans).
    pub mini_locked: bool,
    /// FSNetMapDoubleClickAction: 0 nothing, 1 world map, 2 teleport.
    pub mini_double_click: u8,
    /// MapScale: world map pixels per region.
    pub world_scale: f32,
    /// MapShowPeople / MapShowInfohubs / MapShowTelehubs / MapShowLandForSale.
    pub world_people: bool,
    pub world_infohubs: bool,
    pub world_telehubs: bool,
    pub world_land_for_sale: bool,
    /// MapShowEvents / ShowMatureEvents / ShowAdultEvents.
    pub world_events: bool,
    pub world_mature_events: bool,
    pub world_adult_events: bool,
    /// The inventory's landmarks as pins (the full-frame map's layer; not
    /// in Firestorm).
    pub world_landmarks: bool,
    /// MapShowGridCoords.
    pub world_grid_coords: bool,
    /// FSWorldMapDoubleclickTeleport.
    pub world_double_click_tp: bool,
    /// After a teleport the world map keeps showing the place it showed,
    /// instead of centring on the agent as LLFloaterWorldMap::
    /// onTeleportFinished does (the default). Not in Firestorm.
    pub world_keep_place_on_teleport: bool,
    /// The world map as a globe at every zoom (its Globe switch; not in
    /// Firestorm), on by default since the sectors came (a human choice,
    /// 2026-12-18; earlier files turn it on once, settings version 55). Off,
    /// the flat map, whose widest view goes on to the globe.
    pub world_globe: bool,
    /// The sectors of Second Life's main grid on the world map: named areas
    /// from Veyrn Ashrynthal's community atlas (its Sectors layer,
    /// `ui/worldmap/sectors.rs`; not in Firestorm).
    pub world_sectors: bool,
    /// The regions' faint borders on the world map (its layer options and
    /// the side panel's legend; not in Firestorm).
    pub world_region_borders: bool,
    /// ShowBanLines: 0 hidden, 1 on collision, 2 on proximity.
    pub ban_lines: u8,
}

impl Default for MapSettings {
    fn default() -> Self {
        MapSettings {
            mini_scale: 128.0,
            mini_avatar_name_format: MiniAvatarNameFormat::DisplayAndLegacy,
            // forced to north-up at the first login (llnetmap.cpp)
            mini_rotate: false,
            mini_objects: true,
            mini_physical: false,
            mini_scripted: false,
            mini_temp_on_rez: false,
            mini_property_lines: true,
            mini_for_sale: false,
            mini_collision: true,
            mini_auto_center: true,
            mini_locked: false,
            mini_double_click: 2,
            world_scale: 128.0,
            world_people: true,
            world_infohubs: true,
            world_telehubs: true,
            world_land_for_sale: true,
            world_events: true,
            world_mature_events: true,
            world_adult_events: false,
            world_landmarks: true,
            world_grid_coords: false,
            world_double_click_tp: true,
            world_keep_place_on_teleport: false,
            world_globe: true,
            world_sectors: true,
            world_region_borders: true,
            ban_lines: 1,
        }
    }
}

/// The most the traced shadows' softness goes to (Preferences' sliders).
pub const RT_SOFTNESS_MAX: f32 = 4.0;
/// The traced shadows' default softness, the sun's and the lamps' (decided
/// by the human on 2026-11-22 after the grid tests: crisper and prettier
/// than 1, the size measured, which version 47 moves to it once).
pub const RT_SOFTNESS: f32 = 0.2;
/// The ray tracing quality's levels (`Settings::rt_quality`): Low, Medium,
/// High, the default.
pub const RT_QUALITY_HIGH: u8 = 2;
/// The reflections' normal precision (`Settings::normal_precision`):
/// Automatic, the default, Standard and High.
pub const NORMAL_PRECISION_AUTO: u8 = 0;
pub const NORMAL_PRECISION_STANDARD: u8 = 1;
pub const NORMAL_PRECISION_HIGH: u8 = 2;
/// The most lamps that cast traced shadows (aurora-render's
/// `MAX_TRACED_LIGHTS`).
pub const RT_SHADOW_LAMPS_MAX: u8 = 64;

/// Preferences › Graphics › Ray tracing (aurora-render's rt_shadows.rs):
/// only on a graphics card with ray queries
/// (`aurora_render::RayTracingSupport`); elsewhere the shadow maps stay. Off
/// by default: the Deluxe (RT) level turns on the sun's and the local
/// lights' shadows and the indirect light (`RayTracingSettings::DELUXE`),
/// in the shadow maps' and the screen-space light's place; the reflections,
/// experimental, stay off. The renderer adds what each needs:
/// the sun's shadows only with the shadows, the reflections only with the
/// screen-space ones. (`Default` is all off: what a saved graphics profile
/// written before ray tracing reads.)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct RayTracingSettings {
    /// The sun's and the moon's shadows traced, in the shadow maps' place.
    /// The others trace the scene it builds: none without it.
    pub enabled: bool,
    /// The local lights' shadows.
    pub lights: bool,
    /// The indirect light, in the screen-space one's place.
    pub indirect: bool,
    /// The reflections, in the screen-space ones' place.
    pub reflections: bool,
}

impl RayTracingSettings {
    pub const OFF: RayTracingSettings = RayTracingSettings {
        enabled: false,
        lights: false,
        indirect: false,
        reflections: false,
    };

    /// The shadows traced, the sun's and the local lights', in the shadow
    /// maps' place.
    pub const SHADOWS: RayTracingSettings = RayTracingSettings {
        enabled: true,
        lights: true,
        indirect: false,
        reflections: false,
    };

    /// Deluxe (RT)'s: the shadows and the indirect light traced.
    pub const DELUXE: RayTracingSettings = RayTracingSettings {
        indirect: true,
        ..RayTracingSettings::SHADOWS
    };

    pub fn render(self) -> aurora_render::RayTracing {
        aurora_render::RayTracing {
            shadows: self.enabled,
            lights: self.lights,
            indirect: self.indirect,
            reflections: self.reflections,
        }
    }
}

/// Per-effect choices survive quality changes and the master switch.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(default)]
pub struct WaterEffectsSettings {
    pub enabled: bool,
    pub quality: u8,
    pub waves: bool,
    pub absorption: bool,
    pub fresnel: bool,
    pub wet_ground: bool,
    pub shore_foam: bool,
    pub contact_foam: bool,
    pub crest_foam: bool,
    pub interactions: bool,
    pub caustics: bool,
    pub splashes: bool,
    pub bubbles: bool,
    /// Avatars wet where they were in the water (scene/avatar_wet.rs).
    pub wet_avatars: bool,
    /// The wet look, on the Sea page's "Wet avatars" card
    /// (aurora_render::WaterEffects `wet_darken` and after): how much
    /// darker (1 as drawn, up to 1.5) and shinier (up to 2) wet things get, the
    /// beads, the water line, the drips, whether others get wet, how fast
    /// it dries (0 quick, 1 normal, 2 slow).
    pub wet_darken: f32,
    pub wet_shine: f32,
    pub wet_beads: bool,
    pub wet_line: bool,
    pub wet_drips: bool,
    pub wet_others: bool,
    pub wet_drying: u8,
    /// Debug Settings only, for testing the wet look without water: the own
    /// avatar in water up to this share of its height (0 none).
    pub wet_test_level: f32,
}
impl Default for WaterEffectsSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            quality: 1,
            waves: true,
            absorption: true,
            fresnel: true,
            wet_ground: true,
            shore_foam: true,
            contact_foam: true,
            crest_foam: true,
            interactions: true,
            caustics: true,
            splashes: true,
            bubbles: true,
            wet_avatars: true,
            wet_darken: 1.0,
            wet_shine: 1.0,
            wet_beads: true,
            wet_line: true,
            wet_drips: true,
            wet_others: true,
            wet_drying: 1,
            wet_test_level: 0.0,
        }
    }
}
impl WaterEffectsSettings {
    pub fn render(&self) -> aurora_render::WaterEffects {
        aurora_render::WaterEffects {
            enabled: self.enabled,
            quality: self.quality.min(3),
            particle_budget: 4096,
            waves: self.waves,
            absorption: self.absorption,
            fresnel: self.fresnel,
            wet_ground: self.wet_ground,
            shore_foam: self.shore_foam,
            contact_foam: self.contact_foam,
            crest_foam: self.crest_foam,
            interactions: self.interactions,
            caustics: self.caustics,
            splashes: self.splashes,
            bubbles: self.bubbles,
            wet_avatars: self.wet_avatars,
            wet_darken: if self.wet_darken.is_finite() {
                self.wet_darken.clamp(0.0, 1.5)
            } else {
                1.0
            },
            wet_shine: if self.wet_shine.is_finite() {
                self.wet_shine.clamp(0.0, 2.0)
            } else {
                1.0
            },
            wet_beads: self.wet_beads,
            wet_line: self.wet_line,
            wet_drips: self.wet_drips,
            wet_others: self.wet_others,
            wet_drying: self.wet_drying.min(2),
            wet_test_level: if self.wet_test_level.is_finite() {
                self.wet_test_level.clamp(0.0, 1.0)
            } else {
                0.0
            },
            // (the renderer takes the texture's slot from the frame:
            // FrameParams::water_foam)
            foam_texture: 0,
        }
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn voice_output_device_defaults_to_audio_output_and_survives_settings_round_trip() {
        use super::Settings;

        assert!(Settings::default().audio.voice_output_device.is_empty());
        // An older settings file has no voice-specific output choice. Empty
        // means the selected normal output remains in use.
        let old: Settings = serde_json::from_str(r#"{"audio":{"output_device":"Speakers"}}"#).expect("older preferences");
        assert_eq!(old.audio.output_device, "Speakers");
        assert!(old.audio.voice_output_device.is_empty());

        let mut settings = old;
        settings.audio.voice_output_device = "Headset".into();
        let saved = serde_json::to_vec(&settings).expect("save preferences");
        let restored: Settings = serde_json::from_slice(&saved).expect("restore preferences");
        assert_eq!(restored.audio.output_device, "Speakers");
        assert_eq!(restored.audio.voice_output_device, "Headset");
    }

    #[test]
    fn the_world_map_recentres_after_a_teleport_by_default_and_for_older_preferences() {
        use super::MapSettings;
        assert!(!MapSettings::default().world_keep_place_on_teleport);
        let old: MapSettings = serde_json::from_str(r#"{"world_grid_coords":true}"#).expect("older map preferences");
        assert!(!old.world_keep_place_on_teleport);
        let kept: MapSettings = serde_json::from_str(r#"{"world_keep_place_on_teleport":true}"#).expect("map preferences");
        assert!(kept.world_keep_place_on_teleport);
    }

    #[test]
    fn the_world_map_shows_its_sectors_and_borders_by_default_and_for_older_preferences() {
        use super::MapSettings;
        let new = MapSettings::default();
        assert!(new.world_sectors && new.world_region_borders && new.world_globe);
        // saved before the sectors: both on, the globe as it was saved
        let old: MapSettings = serde_json::from_str(r#"{"world_globe":false}"#).expect("older map preferences");
        assert!(old.world_sectors && old.world_region_borders);
        assert!(!old.world_globe);
        let off: MapSettings = serde_json::from_str(r#"{"world_sectors":false,"world_region_borders":false}"#).expect("map preferences");
        assert!(!off.world_sectors && !off.world_region_borders);
    }

    #[test]
    fn avatar_only_hover_tips_are_off_by_default_and_for_older_preferences() {
        use super::HoverTips;
        assert!(!HoverTips::default().avatars);
        assert!(!HoverTips::default().enabled);
        let old: HoverTips = serde_json::from_str(r#"{"enabled":true,"all_objects":false}"#).expect("older hover preferences");
        assert!(!old.avatars);
        assert!(old.enabled);
        assert!(!old.all_objects);
    }

    #[test]
    fn avatar_rotation_thresholds_default_persist_and_sanitize() {
        let defaults = Settings::default();
        assert_eq!(defaults.avatar_rotate_threshold_slow, 60.0);
        assert_eq!(defaults.avatar_rotate_threshold_fast, 2.0);

        let mut old = serde_json::to_value(&defaults).expect("serialize defaults");
        old.as_object_mut().expect("settings object").remove("avatar_rotate_threshold_slow");
        old.as_object_mut().expect("settings object").remove("avatar_rotate_threshold_fast");

        let migrated: Settings = serde_json::from_value(old).expect("load older settings");
        assert_eq!(migrated.avatar_rotate_threshold_slow, 60.0);
        assert_eq!(migrated.avatar_rotate_threshold_fast, 2.0);

        let mut changed = Settings {
            avatar_rotate_threshold_slow: 13.5,
            avatar_rotate_threshold_fast: 37.25,
            ..Settings::default()
        };

        let saved = serde_json::to_value(&changed).expect("save custom thresholds");
        let loaded: Settings = serde_json::from_value(saved).expect("reload custom thresholds");
        assert_eq!(loaded.avatar_rotate_threshold_slow, 13.5);
        assert_eq!(loaded.avatar_rotate_threshold_fast, 37.25);

        changed.avatar_rotate_threshold_slow = -10.0;
        changed.avatar_rotate_threshold_fast = 200.0;
        let clamped = changed.sanitized();
        assert_eq!(clamped.avatar_rotate_threshold_slow, 0.0);
        assert_eq!(clamped.avatar_rotate_threshold_fast, 180.0);

        let invalid = Settings {
            avatar_rotate_threshold_slow: f32::NAN,
            avatar_rotate_threshold_fast: f32::INFINITY,
            ..Settings::default()
        };
        let repaired = invalid.sanitized();
        assert_eq!(repaired.avatar_rotate_threshold_slow, 60.0);
        assert_eq!(repaired.avatar_rotate_threshold_fast, 2.0);
    }

    #[test]
    fn selection_detail_and_occlusion_persist_independently() {
        let load = |build| {
            let document = serde_json::json!({ "build": build });
            Settings::read_document(document, Path::new("settings.json")).unwrap().0.sanitized()
        };
        for build in [
            serde_json::json!({}),
            serde_json::json!({"selection_mesh_linkset_limit": 0}),
            serde_json::json!({"selection_mesh_linkset_limit": 20}),
        ] {
            let settings = load(build);
            assert!(settings.build.show_detailed_selection && settings.build.occlude_selection);
        }
        let mut settings = Settings::default();
        assert!(settings.build.show_detailed_selection && settings.build.occlude_selection);
        for detailed in [false, true] {
            for occluded in [false, true] {
                settings.build.show_detailed_selection = detailed;
                settings.build.occlude_selection = occluded;
                let saved = serde_json::to_value(settings.to_saved()).unwrap();
                assert!(saved["build"].get("selection_mesh_linkset_limit").is_none());
                let restored = load(saved["build"].clone());
                assert_eq!(restored.build.show_detailed_selection, detailed);
                assert_eq!(restored.build.occlude_selection, occluded);
            }
        }
    }

    #[test]
    fn console_max_lines_defaults_persist_and_sanitize() {
        let old: super::Settings = serde_json::from_str("{}").expect("old synthetic settings");
        assert_eq!(old.chat_console_max_lines, 40);
        for (saved, expected) in [(0, 0), (3, 3), (50, 50), (u32::MAX, 50)] {
            let settings = super::Settings {
                chat_console_max_lines: saved,
                ..Default::default()
            }
            .sanitized();
            assert_eq!(settings.chat_console_max_lines, expected);
            let json = serde_json::to_string(&settings).expect("synthetic settings JSON");
            let loaded: super::Settings = serde_json::from_str(&json).expect("saved synthetic settings");
            assert_eq!(loaded.chat_console_max_lines, expected);
        }
    }

    #[test]
    fn automatic_texture_budget_uses_shared_heap_only_for_integrated_gpus() {
        use super::auto_texture_budget;
        assert_eq!(auto_texture_budget(Some(512), Some(7800), true), 3900);
        // Discrete automatic sizing keeps the old 70% / 1.5 GB reserve rule.
        assert_eq!(auto_texture_budget(Some(8192), Some(7800), false), 5734);
        // When the system heap cannot be identified, the existing safe
        // integrated default remains in force.
        assert_eq!(auto_texture_budget(Some(512), None, true), 2048);
    }

    #[test]
    fn the_last_login_survives_a_restart_only_with_the_user_name() {
        use super::Settings;
        let old: Settings = serde_json::from_str("{}").expect("older preferences");
        assert_eq!(old.last_login, None);
        for remember in [true, false] {
            let settings = Settings {
                username: "synthetic-browsed".into(),
                remember_username: remember,
                last_login: Some(("synthetic-grid".into(), "synthetic-last".into())),
                ..Settings::default()
            };
            let bytes = serde_json::to_vec(&settings.to_saved()).expect("save preferences");
            let restored: Settings = serde_json::from_slice(&bytes).expect("restart");
            assert_eq!(
                restored.last_login,
                remember.then(|| ("synthetic-grid".to_owned(), "synthetic-last".to_owned()))
            );
        }
    }

    #[test]
    fn appearance_camera_and_pose_preferences_default_on_and_persist_independently() {
        use super::Settings;
        let old: Settings = serde_json::from_str("{}").expect("older preferences");
        assert!(old.appearance_camera_movement && old.customize_animation);
        for camera in [false, true] {
            for pose in [false, true] {
                let settings = Settings {
                    appearance_camera_movement: camera,
                    customize_animation: pose,
                    ..Settings::default()
                };
                let bytes = serde_json::to_vec(&settings).expect("save preferences");
                let restored: Settings = serde_json::from_slice(&bytes).expect("restart");
                assert_eq!((restored.appearance_camera_movement, restored.customize_animation), (camera, pose));
            }
        }
    }

    #[test]
    fn cursor_preferences_keep_defaults_and_clamp_both_saved_sizes() {
        use super::Settings;
        let old: Settings = serde_json::from_str("{}").expect("older preferences");
        assert_eq!(old.pointer.size, 32);
        assert_eq!(old.pointer.touch_size, 32);
        assert_eq!(old.pointer.look, crate::cursors::PointerLook::System);
        assert_eq!(old.pointer.touch_look, crate::cursors::TouchLook::Finger);

        for (size, touch_size, expected_size, expected_touch_size) in [(0, 90, 16, 64), (48, 24, 48, 24), (90, 0, 64, 16)] {
            let settings = Settings {
                pointer: crate::cursors::Preferences {
                    size,
                    touch_size,
                    ..Default::default()
                },
                ..Settings::default()
            }
            .sanitized();
            assert_eq!(settings.pointer.size, expected_size);
            assert_eq!(settings.pointer.touch_size, expected_touch_size);
        }
    }

    #[test]
    fn projector_shadow_budget_survives_restart_and_clamps_untrusted_values() {
        use super::Settings;
        let old: Settings = serde_json::from_str("{}").expect("old preferences");
        assert_eq!(old.projector_shadow_limit, 2);
        for (requested, expected) in [(0, 1), (2, 2), (10, 10), (255, 16)] {
            let settings = Settings {
                projector_shadow_limit: requested,
                ..Settings::default()
            }
            .sanitized();
            let bytes = serde_json::to_vec(&settings).expect("save preferences");
            let restored: Settings = serde_json::from_slice(&bytes).expect("restore preferences");
            assert_eq!(restored.projector_shadow_limit, expected);
            assert_eq!(restored.render_settings().projector_shadow_limit, expected);
        }
        let disabled = Settings {
            projector_shadows: false,
            projector_shadow_limit: 10,
            ..Settings::default()
        };
        assert_eq!(disabled.render_settings().projector_shadow_limit, 0);
    }

    #[test]
    fn draw_distance_goes_to_1024_like_the_legacy_slider() {
        for (asked, kept) in [(16.0, 32.0), (512.0, 512.0), (1024.0, 1024.0), (2000.0, 1024.0)] {
            let s = super::Settings {
                draw_distance: asked,
                ..Default::default()
            }
            .sanitized();
            assert_eq!(s.draw_distance, kept, "{asked} m");
        }
    }

    #[test]
    fn probe_range_reaches_as_far_as_the_draw_distance() {
        // the largest probe range keeps the whole draw distance's reach; the
        // default stays 512 m
        assert_eq!(super::Settings::default().probe_range, 512.0);
        for (asked, kept) in [(8.0, 32.0), (512.0, 512.0), (1024.0, 1024.0), (5000.0, 1024.0), (f32::NAN, 512.0)] {
            let s = super::Settings {
                probe_range: asked,
                ..Default::default()
            }
            .sanitized();
            assert_eq!(s.probe_range, kept, "{asked} m");
        }
    }

    #[test]
    fn probe_refresh_is_kept_on_its_slider() {
        assert_eq!(super::Settings::default().probe_refresh, 60);
        for (asked, kept) in [(0, 5), (5, 5), (20, 20), (60, 60), (240, 60)] {
            let s = super::Settings {
                probe_refresh: asked,
                ..Default::default()
            }
            .sanitized();
            assert_eq!(s.probe_refresh, kept, "{asked} captures a second");
        }
    }

    #[test]
    fn planet_curvature_is_off_by_default_on_the_earth_and_kept_on_its_slider() {
        let s = super::Settings::default();
        assert!(!s.planet_curvature);
        assert_eq!(s.planet_radius(), None);
        assert_eq!(s.planet_radius_km, 6371.0);
        for (asked, kept) in [(1.0, 1000.0), (6371.0, 6371.0), (1.0e9, 100_000.0), (f32::NAN, 6371.0)] {
            let s = super::Settings {
                planet_curvature: true,
                planet_radius_km: asked,
                ..Default::default()
            }
            .sanitized();
            assert_eq!(s.planet_radius_km, kept, "{asked} km");
            assert_eq!(s.planet_radius(), Some(kept * 1000.0));
        }
    }

    #[test]
    fn the_toast_gap_starts_at_the_legacy_seven_and_stays_on_its_slider() {
        // ToastGap: 7 px by default, whole pixels from 0 to 30
        assert_eq!(super::Settings::default().toast_gap, 7.0);
        for (asked, kept) in [(-4.0, 0.0), (0.0, 0.0), (12.4, 12.0), (30.0, 30.0), (99.0, 30.0), (f32::NAN, 7.0)] {
            let s = super::Settings {
                toast_gap: asked,
                ..Default::default()
            }
            .sanitized();
            assert_eq!(s.toast_gap, kept, "{asked} px");
        }
        // preferences saved before the setting existed take the default
        let old: super::Settings = serde_json::from_str("{}").expect("empty settings");
        assert_eq!(old.toast_gap, 7.0);
    }

    #[test]
    fn legacy_chat_import_at_login_defaults_on_and_keeps_a_saved_off() {
        use super::Settings;
        assert!(Settings::default().log_import_at_login);
        // preferences saved before the setting existed
        let old: Settings = serde_json::from_str("{}").expect("older preferences");
        assert!(old.log_import_at_login);
        let off: Settings = serde_json::from_str(r#"{"log_import_at_login":false}"#).expect("preferences");
        assert!(!off.log_import_at_login);
    }

    #[test]
    fn gi_probes_default_on_keep_a_saved_off_and_reach_the_renderer() {
        use super::Settings;
        assert!(Settings::default().rt_gi_probes);
        assert!(Settings::default().render_settings().rt_tuning.probes);
        // preferences saved before the setting existed
        let old: Settings = serde_json::from_str("{}").expect("older preferences");
        assert!(old.rt_gi_probes);
        let off: Settings = serde_json::from_str(r#"{"rt_gi_probes":false}"#).expect("preferences");
        assert!(!off.render_settings().rt_tuning.probes);
    }

    #[test]
    fn the_normal_precision_defaults_to_automatic_and_reaches_the_renderer() {
        use super::{NORMAL_PRECISION_AUTO, NORMAL_PRECISION_HIGH, NORMAL_PRECISION_STANDARD, Settings};
        use aurora_render::NormalPrecision;
        assert_eq!(Settings::default().normal_precision, NORMAL_PRECISION_AUTO);
        // preferences saved before the setting existed
        let old: Settings = serde_json::from_str("{}").expect("older preferences");
        assert_eq!(old.normal_precision, NORMAL_PRECISION_AUTO);
        assert_eq!(old.render_settings().normal_precision, NormalPrecision::Auto);
        // (a value no level has is read as Automatic)
        for (saved, drawn) in [
            (NORMAL_PRECISION_AUTO, NormalPrecision::Auto),
            (NORMAL_PRECISION_STANDARD, NormalPrecision::Standard),
            (NORMAL_PRECISION_HIGH, NormalPrecision::High),
            (9, NormalPrecision::Auto),
        ] {
            let s = Settings {
                normal_precision: saved,
                ..Settings::default()
            };
            assert_eq!(s.render_settings().normal_precision, drawn, "{saved}");
        }
        let unknown = Settings {
            normal_precision: 9,
            ..Settings::default()
        };
        assert_eq!(unknown.sanitized().normal_precision, NORMAL_PRECISION_AUTO);
        // what the photo quality's memory estimate counts
        let traced = Settings {
            shadow_quality: 2,
            ray_tracing: super::RayTracingSettings {
                enabled: true,
                reflections: true,
                ..Settings::default().ray_tracing
            },
            ..Settings::default()
        };
        assert!(traced.normals_high());
        assert!(
            !Settings {
                shadow_quality: 0,
                ..traced.clone()
            }
            .normals_high()
        );
        assert!(!Settings::default().normals_high());
        assert!(
            Settings {
                normal_precision: NORMAL_PRECISION_HIGH,
                ..Settings::default()
            }
            .normals_high()
        );
        assert!(
            !Settings {
                normal_precision: NORMAL_PRECISION_STANDARD,
                ..traced
            }
            .normals_high()
        );
        // the graphics levels leave it alone
        for level in crate::graphics_presets::Preset::ALL {
            let mut s = Settings {
                normal_precision: NORMAL_PRECISION_HIGH,
                ..Settings::default()
            };
            level.apply(&mut s);
            assert_eq!(s.normal_precision, NORMAL_PRECISION_HIGH, "{level:?}");
        }
    }

    #[test]
    fn the_ray_tracing_quality_defaults_to_high_and_lowers_the_samples_only() {
        use super::{RT_QUALITY_HIGH, Settings};
        use aurora_render::LampQuality;
        let high = Settings::default();
        assert_eq!(high.rt_quality, RT_QUALITY_HIGH);
        // preferences saved before the setting existed keep today's image
        let old: Settings = serde_json::from_str("{}").expect("older preferences");
        assert_eq!(old.rt_quality, RT_QUALITY_HIGH);
        let t = high.render_settings().rt_tuning;
        assert_eq!(LampQuality::of(t), LampQuality::HIGH);
        if aurora_render::RtTuning::gi_quality_from_env().is_none() {
            let full = aurora_render::RtTuning::default().with_gi_quality(2);
            assert_eq!(
                (t.gi_step, t.gi_probe_updates, t.gi_neighbours),
                (full.gi_step, full.gi_probe_updates, full.gi_neighbours)
            );
        }
        for level in 0..=RT_QUALITY_HIGH + 3 {
            let s = Settings {
                rt_quality: level,
                rt_shadow_lamps: 5,
                ..Settings::default()
            };
            let t = s.render_settings().rt_tuning;
            let q = Settings::rt_lamp_quality(level);
            assert_eq!(
                (t.lamp_reuse, t.lamp_denoise, t.sun_more),
                (q.reuse, q.denoise, q.sun_more),
                "{level}"
            );
            // the lamps' count stays the slider's; the other effects stay on
            assert_eq!(t.lamps, 5, "{level}");
            assert_eq!((t.probes, t.projectors), (s.rt_gi_probes, s.projector_shadows), "{level}");
            assert_eq!(
                (t.sun_softness, t.lamp_softness),
                (s.rt_sun_softness, s.rt_lamp_softness),
                "{level}"
            );
        }
        assert_eq!(Settings::rt_lamp_quality(0), LampQuality::LOW);
        assert_eq!(Settings::rt_lamp_quality(1), LampQuality::MEDIUM);
        assert_eq!(Settings::rt_lamp_quality(9), LampQuality::HIGH);
    }

    #[test]
    fn auto_accept_inventory_defaults_off_and_preserves_saved_choices() {
        assert!(!super::Settings::default().auto_accept_inventory);
        let old: super::Settings = serde_json::from_str("{}").expect("older preferences");
        assert!(!old.auto_accept_inventory);
        assert!(old.auto_accept_inventory_chat && old.auto_accept_inventory_notify);
        for enabled in [false, true] {
            for chat in [false, true] {
                for notify in [false, true] {
                    let settings = super::Settings {
                        auto_accept_inventory: enabled,
                        auto_accept_inventory_chat: chat,
                        auto_accept_inventory_notify: notify,
                        ..Default::default()
                    };
                    let bytes = serde_json::to_vec(&settings).expect("saved preferences");
                    let loaded: super::Settings = serde_json::from_slice(&bytes).expect("restored preferences");
                    assert_eq!(
                        (
                            loaded.auto_accept_inventory,
                            loaded.auto_accept_inventory_chat,
                            loaded.auto_accept_inventory_notify
                        ),
                        (enabled, chat, notify)
                    );
                }
            }
        }
    }

    #[test]
    fn render_scale_defaults_native_and_survives_profile_round_trip() {
        let mut settings = Settings::default();
        assert_eq!(settings.render_settings().render_scale_percent, 100);
        settings.render_scale_percent = 67;
        let saved = serde_json::to_vec(&settings).expect("settings JSON");
        let loaded: Settings = serde_json::from_slice(&saved).expect("settings JSON");
        assert_eq!(loaded.render_settings().render_scale_percent, 67);
        settings.render_scale_percent = 0;
        assert_eq!(settings.sanitized().render_settings().render_scale_percent, 50);
    }

    #[test]
    fn automatic_flight_preferences_default_on_and_keep_independent_saved_choices() {
        use super::Settings;
        for json in ["{}", r#"{"automatic_fly":false}"#, r#"{"automatic_land":false}"#] {
            let loaded: Settings = serde_json::from_str(json).expect("synthetic older preferences");
            assert_eq!(loaded.automatic_fly, !json.contains("automatic_fly"));
            assert_eq!(loaded.automatic_land, !json.contains("automatic_land"));
        }
        for automatic_fly in [false, true] {
            for automatic_land in [false, true] {
                let original = Settings {
                    automatic_fly,
                    automatic_land,
                    ..Settings::default()
                };
                let bytes = serde_json::to_vec(&original).expect("serialize automatic flight choices");
                let loaded: Settings = serde_json::from_slice(&bytes).expect("restore automatic flight choices");
                assert_eq!((loaded.automatic_fly, loaded.automatic_land), (automatic_fly, automatic_land));
            }
        }
    }

    /// The early read of `allow_overlays` agrees with the full settings and
    /// keeps the overlays out on any doubt.
    #[test]
    fn overlays_are_allowed_only_when_the_file_says_so() {
        assert!(super::allow_overlays_in(Some(br#"{"draw_distance":96,"allow_overlays":true}"#)));
        for file in [
            Some(&br#"{"allow_overlays":false}"#[..]),
            Some(br#"{"allow_overlays":"yes"}"#),
            Some(br#"{"draw_distance":96}"#),
            Some(b"not json"),
            None,
        ] {
            assert!(!super::allow_overlays_in(file), "{file:?}");
        }
        assert!(!super::Settings::default().allow_overlays);
        let saved = serde_json::to_vec(&super::Settings {
            allow_overlays: true,
            ..Default::default()
        })
        .expect("settings json");
        assert!(super::allow_overlays_in(Some(&saved)));
    }

    /// The splash's early read of the language agrees with the settings.
    #[test]
    fn the_splash_reads_the_saved_language() {
        let language = |file: Option<&[u8]>| super::language_in(file).0;
        assert_eq!(language(Some(br#"{"draw_distance":96,"language":"fr"}"#)), "fr");
        for file in [Some(&br#"{"language":7}"#[..]), Some(b"not json"), None] {
            assert_eq!(language(file), "default", "{file:?}");
        }
        let saved = serde_json::to_vec(&super::Settings {
            language: "ja".into(),
            ..Default::default()
        })
        .expect("settings json");
        assert_eq!(super::language_in(Some(&saved)), ("ja".into(), None));
    }

    /// The language file is read at startup only when its use is chosen.
    #[test]
    fn the_splash_reads_the_language_file_when_it_is_chosen() {
        let saved = |on: bool, file: &str| {
            serde_json::to_vec(&super::Settings {
                language: "fr".into(),
                custom_language: on,
                custom_language_file: file.into(),
                ..Default::default()
            })
            .expect("settings json")
        };
        let file = r"C:\translations\de.ftl";
        assert_eq!(super::language_in(Some(&saved(true, file))), ("fr".into(), Some(file.into())));
        assert_eq!(super::language_in(Some(&saved(false, file))).1, None, "not chosen");
        assert_eq!(super::language_in(Some(&saved(true, ""))).1, None, "no file");
        assert_eq!(super::language_in(Some(br#"{"custom_language":"yes"}"#)).1, None);
    }

    /// The teleport history's zone: SLT by default (FSTPHistoryTZ), each
    /// choice kept, anything unknown back to SLT with the rest of the file.
    #[test]
    fn the_history_zone_is_slt_unless_chosen() {
        let read = |json: &str| serde_json::from_str::<super::Settings>(json).expect("settings");
        assert_eq!(read("{}").tp_history_zone, super::HistoryZone::Slt);
        for zone in [super::HistoryZone::Utc, super::HistoryZone::Slt, super::HistoryZone::Local] {
            let saved = serde_json::to_string(&super::Settings {
                tp_history_zone: zone,
                ..Default::default()
            })
            .expect("settings json");
            assert_eq!(read(&saved).tp_history_zone, zone);
        }
        let odd = read(r#"{"tp_history_zone":"Mars"}"#);
        assert_eq!(odd.tp_history_zone, super::HistoryZone::Slt);
    }

    /// UTC, a clock time of the first version (#453), and an unknown name
    /// come back as SLT, the rest of the island kept.
    #[test]
    fn a_saved_utc_clock_falls_back_to_slt() {
        let read = |json: &str| serde_json::from_str::<super::SystemIsland>(json).expect("system island");
        let utc = read(r#"{"clock_zone":"Utc","clock_seconds":false,"ping":false}"#);
        assert_eq!(utc.clock_zone, super::ClockZone::Slt);
        assert!(!utc.clock_seconds && !utc.ping);
        assert_eq!(read(r#"{"clock_zone":"Mars"}"#).clock_zone, super::ClockZone::Slt);
        assert_eq!(read(r#"{"clock_zone":"Local"}"#).clock_zone, super::ClockZone::Local);
        assert_eq!(read("{}").clock_format, super::ClockFormat::Auto);
        let local = super::SystemIsland {
            clock_zone: super::ClockZone::Local,
            ..Default::default()
        };
        assert_eq!(read(&serde_json::to_string(&local).expect("json")), local);
    }

    #[test]
    fn scripted_object_double_click_defaults_on_and_round_trips() {
        let missing: Settings = serde_json::from_str("{}").expect("old settings without preference");
        assert!(missing.double_click_scripted);

        let mut changed = missing;
        changed.double_click_scripted = false;
        let saved = serde_json::to_value(&changed).expect("save preference");
        let loaded: Settings = serde_json::from_value(saved).expect("reload preference");
        assert!(!loaded.double_click_scripted);
    }

    #[test]
    fn only_animesh_take_a_left_click_by_default_and_each_choice_round_trips() {
        use crate::scene::drawn::RiggedClicks;
        let missing: Settings = serde_json::from_str("{}").expect("old settings without the preferences");
        assert_eq!(missing.rigged_clicks(), RiggedClicks::default());
        assert!(missing.rigged_click_animesh && !missing.rigged_click_own && !missing.rigged_click_others);

        for (animesh, own, others) in [(false, false, false), (true, true, false), (true, false, true)] {
            let mut changed = missing.clone();
            changed.rigged_click_animesh = animesh;
            changed.rigged_click_own = own;
            changed.rigged_click_others = others;
            let saved = serde_json::to_value(&changed).expect("save the preferences");
            let loaded: Settings = serde_json::from_value(saved).expect("reload the preferences");
            assert_eq!(loaded.rigged_clicks(), RiggedClicks { animesh, own, others }, "each switch alone");
        }
    }

    #[test]
    fn a_shutter_turned_off_in_the_interface_sounds_stays_quiet() {
        let fresh: super::Settings = serde_json::from_str("{}").expect("fresh settings");
        assert!(
            fresh.sanitized().snapshot.sound,
            "the shutter sounds by default, like the Legacy Viewer"
        );
        for (play, sound) in [(false, false), (true, true)] {
            let old: super::Settings = serde_json::from_value(serde_json::json!({
                "audio": { "ui": { "play": { "Snapshot": play, "Click": false } } },
            }))
            .expect("former shutter switch");
            let migrated = old.sanitized();
            assert_eq!(migrated.snapshot.sound, sound);
            assert!(!migrated.audio.ui.play.contains_key("Snapshot"), "one switch is left");
            assert_eq!(migrated.audio.ui.play.get("Click"), Some(&false), "the other sounds are kept");
        }
        let quiet: super::Settings =
            serde_json::from_value(serde_json::json!({ "snapshot": { "sound": false } })).expect("quiet snapshots");
        assert!(!quiet.sanitized().snapshot.sound);
    }

    #[test]
    fn plate_click_preferences_preserve_old_settings_and_independent_choices() {
        let old: super::Settings = serde_json::from_str(r#"{"plate_click":"Profile"}"#).expect("old plate setting");
        assert_eq!(old.plate_click, super::PlateClick::Profile);
        assert_eq!(old.plate_shift_click, super::PlateClick::Nothing);
        assert_eq!(old.plate_ctrl_click, super::PlateClick::Nothing);
        for action in super::PlateClick::ALL {
            let original = super::Settings {
                plate_click: super::PlateClick::Profile,
                plate_shift_click: action,
                plate_ctrl_click: super::PlateClick::Menu,
                ..Default::default()
            };
            let bytes = serde_json::to_vec(&original).expect("synthetic plate choices");
            let saved: super::Settings = serde_json::from_slice(&bytes).expect("read plate choices");
            let saved = saved.sanitized();
            assert_eq!(saved.plate_click, original.plate_click);
            assert_eq!(saved.plate_shift_click, original.plate_shift_click);
            assert_eq!(saved.plate_ctrl_click, original.plate_ctrl_click);
        }
    }

    #[test]
    fn browser_behavior_round_trips_and_old_settings_keep_aurora_routing() {
        let old: Settings = serde_json::from_str(r#"{"browser_home_page":"https://example.net/"}"#).expect("old settings");
        assert_eq!(old.browser_behavior, BrowserBehavior::BuiltInForSecondLife);
        // an ordinary link still opens in the system browser, as before the choice existed
        assert!(crate::link_trust::should_use_system_browser(
            "https://example.org/chat",
            old.browser_behavior,
            crate::link_trust::BrowserEntryPoint::Link
        ));
        let old_saved = serde_json::to_string(&old).expect("save old settings");
        let old_reloaded: Settings = serde_json::from_str(&old_saved).expect("reload old settings");
        assert_eq!(old_reloaded.browser_behavior, BrowserBehavior::BuiltInForSecondLife);

        for behavior in [
            BrowserBehavior::SystemForAll,
            BrowserBehavior::BuiltInForSecondLife,
            BrowserBehavior::BuiltInForAll,
        ] {
            let original = Settings {
                browser_behavior: behavior,
                ..Settings::default()
            };
            let json = serde_json::to_string(&original).expect("save browser choice");
            let reloaded: Settings = serde_json::from_str(&json).expect("reload browser choice");
            assert_eq!(reloaded.browser_behavior, behavior);
        }
    }

    /// A settings file another program held too long is not a first launch:
    /// the session runs on the defaults and leaves the player's file as it
    /// is; only an absent file is a new profile, saved as usual.
    #[test]
    fn a_refused_settings_file_is_never_overwritten_with_the_defaults() {
        use crate::atomic_file::Published;
        let path = scratch_settings_file();
        let player = Settings {
            draw_distance: 333.0,
            ..Settings::default()
        };
        player.save_to(&path);
        let before = std::fs::read(&path).expect("saved settings");
        let held = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        let session = Settings::load_read(&path, Published::Refused(held));
        assert!(!session.new_profile, "a refused file is no first launch");
        assert!(session.save_blocked);
        session.save_to(&path);
        session.clone().save_to(&path);
        // Reset everything starts from what this session holds, not from the
        // file it could not read: still not saved over it
        let mut reset = session.clone();
        reset.reset_keeping_account();
        reset.save_to(&path);
        assert_eq!(
            std::fs::read(&path).expect("file kept"),
            before,
            "the player's file is left as it is"
        );
        let fresh = Settings::load_read(&path, Published::Absent);
        assert!(fresh.new_profile && !fresh.save_blocked);
        fresh.save_to(&path);
        assert_ne!(std::fs::read(&path).expect("new profile saved"), before);
        assert_eq!(Settings::load_from(&path).draw_distance, fresh.draw_distance);
    }

    #[test]
    fn the_old_2fa_value_stays_in_the_file_alone_until_the_store_has_it() {
        let path = scratch_settings_file();
        let mut settings = Settings {
            mfa_hash: "synthetic-legacy-authorization".into(),
            ..Settings::default()
        };
        settings.save_to(&path);
        assert!(
            std::fs::read_to_string(&path)
                .expect("saved")
                .contains("synthetic-legacy-authorization")
        );
        assert_eq!(Settings::load_from(&path).mfa_hash, "synthetic-legacy-authorization");
        // never in another copy of the settings
        assert!(serde_json::to_value(&settings).expect("json").get("mfa_hash").is_none());
        let backup = serde_json::to_string(&backup::Backup::new(&settings, None)).expect("json");
        assert!(!backup.contains("synthetic-legacy-authorization"));
        // a file of the version before names no account: the one the file
        // names, which then stays through an account switch
        let loaded = Settings::load_from(&path);
        let first = (loaded.login_uri(), loaded.username.trim().to_lowercase());
        assert!(loaded.legacy_mfa_for(&first));
        let mut switched = loaded.clone();
        switched.username = "synthetic.other-account".into();
        assert!(!switched.legacy_mfa_for(&(switched.login_uri(), "synthetic.other-account".into())));
        switched.save_to(&path);
        let reloaded = Settings::load_from(&path);
        assert_eq!(reloaded.username, "synthetic.other-account");
        assert!(reloaded.legacy_mfa_for(&first), "still the first account's");
        // the store took it: the file no longer holds it
        settings.clear_legacy_mfa();
        settings.save_to(&path);
        assert!(Settings::load_from(&path).mfa_hash.is_empty());
        assert!(!std::fs::read_to_string(&path).expect("saved").contains("mfa_hash"));
    }

    #[test]
    fn construction_layout_is_saved_locally_and_shared_between_accounts() {
        use crate::build::layout::{Item, Panel};
        let path = scratch_settings_file();
        let first = uuid::Uuid::from_u128(101);
        let second = uuid::Uuid::from_u128(102);
        let mut settings = Settings::default();
        settings.select_hover_account(first);
        settings.build.layout.place(Item::Actions, Panel::Settings, Some(Item::Snap), false);
        settings.build.layout.place(Item::Shape, Panel::Hidden, None, false);
        settings.build.transform_expanded = false;
        settings.build.grid_resolution = 1.25;
        let expected = settings.build.clone();
        settings.save_to(&path);
        let mut other = Settings::load_from(&path);
        other.select_hover_account(second);
        assert_eq!(other.build, expected);
        other.build.layout.place(Item::Shape, Panel::Navigation, Some(Item::General), true);
        other.build.snap = false;
        let expected = other.build.clone();
        other.save_to(&path);
        let mut reopened = Settings::load_from(&path);
        reopened.select_hover_account(first);
        assert_eq!(reopened.build, expected);
        let written: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert!(
            written["build"]["layout"].is_object(),
            "Construction uses the global preference object"
        );
    }
    #[test]
    fn water_choices_round_trip_and_quality_does_not_reset_effects() {
        let mut settings = super::WaterEffectsSettings {
            enabled: true,
            quality: 255,
            bubbles: false,
            caustics: false,
            ..Default::default()
        };
        let json = serde_json::to_string(&settings).unwrap();
        let loaded: super::WaterEffectsSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(settings, loaded);
        assert_eq!(loaded.render().quality, 3);
        let flags = settings.render().flags();
        settings.quality = 0;
        assert_eq!(settings.render().flags(), flags);
        settings.enabled = false;
        assert_eq!(settings.render().flags(), 0);
        settings.enabled = true;
        assert_eq!(settings.render().flags(), flags);
        let old: super::WaterEffectsSettings = serde_json::from_str("{\"enabled\":false}").unwrap();
        assert!(!old.enabled);
        assert!(old.bubbles);
    }
    use super::*;

    #[test]
    fn name_tag_preferences_preserve_old_defaults_and_saved_choices() {
        let old: Settings = serde_json::from_str("{}").expect("synthetic old settings");
        assert!(old.show_own_name_tag && old.show_friend_name_tags && old.show_other_name_tags);
        assert!(!old.temporary_name_tags);
        assert_eq!(old.name_tag_show_seconds, 10.0);
        let original = Settings {
            show_own_name_tag: false,
            show_friend_name_tags: false,
            show_other_name_tags: false,
            temporary_name_tags: true,
            name_tag_show_seconds: 27.0,
            ..Default::default()
        };
        let bytes = serde_json::to_vec(&original).expect("serialize synthetic settings");
        let saved: Settings = serde_json::from_slice(&bytes).expect("read synthetic settings");
        let saved = saved.sanitized();
        assert!(!saved.show_own_name_tag && !saved.show_friend_name_tags && !saved.show_other_name_tags);
        assert!(saved.temporary_name_tags);
        assert_eq!(saved.name_tag_show_seconds, 27.0);
        for (value, expected) in [(-1.0, 1.0), (100.0, 60.0), (f32::NAN, 10.0), (f32::INFINITY, 10.0)] {
            let bounded = Settings {
                name_tag_show_seconds: value,
                ..Default::default()
            }
            .sanitized();
            assert_eq!(bounded.name_tag_show_seconds, expected);
        }
    }

    use crate::keybinds::{Action, Input};
    use winit::keyboard::KeyCode;

    #[test]
    fn notecard_view_defaults_to_classic_and_last_choice_survives_restart() {
        use crate::ui::inventory::NotecardView;

        let path = scratch_settings_file();
        for old in ["{}", r#"{"inventory":{"search_library":false}}"#] {
            std::fs::write(&path, old).expect("synthetic old settings");
            assert_eq!(Settings::load_from(&path).inventory.notecard_view, NotecardView::Classic);
        }
        let mut settings = Settings::load_from(&path);
        for view in [NotecardView::Markdown, NotecardView::Classic, NotecardView::Edit] {
            settings.inventory.notecard_view = view;
            settings.save_to(&path);
            settings = Settings::load_from(&path);
            assert_eq!(settings.inventory.notecard_view, view);
            assert!(!settings.inventory.search_library, "other saved preferences survive");
        }
    }

    #[test]
    fn teleport_confirmation_is_on_for_old_settings_and_survives_reload() {
        let old: Settings = serde_json::from_str("{}").expect("synthetic old settings");
        assert!(old.confirm_teleports);
        let original = Settings {
            confirm_teleports: false,
            ..Settings::default()
        };
        let saved = serde_json::to_vec(&original).expect("serialize synthetic settings");
        let loaded: Settings = serde_json::from_slice(&saved).expect("reload synthetic settings");
        assert!(!loaded.sanitized().confirm_teleports);
    }

    #[test]
    fn recent_emojis_are_hidden_by_default_and_survive_reload() {
        assert!(!Settings::default().show_recent_emojis, "off by default");
        let old: Settings = serde_json::from_str("{}").expect("synthetic old settings");
        assert!(!old.show_recent_emojis);
        let original = Settings {
            show_recent_emojis: true,
            ..Settings::default()
        };
        let saved = serde_json::to_vec(&original).expect("serialize synthetic preference");
        let loaded: Settings = serde_json::from_slice(&saved).expect("reload synthetic preference");
        assert!(loaded.sanitized().show_recent_emojis);
        // a profile that kept the favourites' switch of 0.9.x, removed since
        // (favourites are always there): it loads, the switch is dropped
        let kept: Settings = serde_json::from_str(r#"{"favorite_emojis":true}"#).expect("a profile with the removed switch");
        assert!(!serde_json::to_string(&kept).expect("serialize").contains("favorite_emojis"));
    }

    /// The recent emojis' row is turned by a right click on the emoji
    /// button by default, for a profile saved before the choice too, and
    /// each choice survives a reload.
    #[test]
    fn the_right_click_is_the_default_toggle_of_recent_emojis_and_each_choice_survives_reload() {
        assert_eq!(
            Settings::default().recent_emojis_toggle,
            RecentEmojisToggle::RightClick,
            "the right click by default"
        );
        let old: Settings = serde_json::from_str("{}").expect("synthetic old settings");
        assert_eq!(
            old.recent_emojis_toggle,
            RecentEmojisToggle::RightClick,
            "a profile from before the choice too"
        );
        for toggle in [RecentEmojisToggle::Arrow, RecentEmojisToggle::Off, RecentEmojisToggle::RightClick] {
            let original = Settings {
                recent_emojis_toggle: toggle,
                ..Settings::default()
            };
            let saved = serde_json::to_vec(&original).expect("serialize synthetic preference");
            let loaded: Settings = serde_json::from_slice(&saved).expect("reload synthetic preference");
            assert_eq!(loaded.sanitized().recent_emojis_toggle, toggle);
        }
    }

    #[test]
    fn chat_channel_selector_is_hidden_by_default_and_survives_reload() {
        assert!(!Settings::default().show_chat_channel);
        let old: Settings = serde_json::from_str("{}").expect("synthetic old settings");
        assert!(!old.show_chat_channel);
        for show_chat_channel in [false, true] {
            let original = Settings {
                show_chat_channel,
                ..Settings::default()
            };
            let saved = serde_json::to_vec(&original).expect("serialize synthetic channel preference");
            let loaded: Settings = serde_json::from_slice(&saved).expect("reload synthetic channel preference");
            assert_eq!(loaded.sanitized().show_chat_channel, show_chat_channel);
        }
    }

    /// The defaults decided against an earlier one; a choice against them is
    /// kept at each load.
    #[test]
    fn the_defaults_are_these_and_a_choice_against_them_stays() {
        let d = Settings::default().sanitized();
        assert!(d.chat_keep_focus && d.background_fps_cap && d.object_fade && d.lod_lighten && d.maps.world_globe);
        assert!(!d.arrow_keys_always_move && !d.show_perf && !d.sim_version_alert && !d.audio.music_autoplay);
        assert!(d.build.limit_select_distance && d.colors.relation_names);
        assert!(!d.camera.disable_constraints && !d.camera.ignore_sim_constraints);
        assert_eq!((d.tonemapper, d.complexity_notice_seconds, d.font.as_str()), (1, 0, "Inter"));
        assert_eq!(d.lookat.aim, crate::world::lookat::Aim::Direction);
        assert_eq!(d.chat_bar, ChatBar::Always);
        assert_eq!(d.ray_tracing, RayTracingSettings::OFF);
        let mut chosen = Settings::default();
        (chosen.chat_keep_focus, chosen.background_fps_cap, chosen.object_fade) = (false, false, false);
        (chosen.show_perf, chosen.sim_version_alert, chosen.audio.music_autoplay) = (true, true, true);
        chosen.camera.disable_constraints = true;
        let kept = chosen.sanitized().sanitized();
        assert!(!kept.chat_keep_focus && !kept.background_fps_cap && !kept.object_fade);
        assert!(kept.show_perf && kept.sim_version_alert && kept.audio.music_autoplay && kept.camera.disable_constraints);
    }

    #[test]
    fn recent_sort_missing_from_old_settings_gets_the_new_default() {
        let loaded = serde_json::from_str::<Settings>(r#"{"settings_version":39,"inventory":{}}"#)
            .expect("old settings without Recent sort")
            .sanitized();
        assert_eq!(loaded.inventory.recent_sort, Settings::default().inventory.recent_sort);
        assert!(loaded.inventory.recent_sort.by_date);
        assert!(!loaded.inventory.recent_sort.folders_by_name);
        assert!(!loaded.inventory.recent_sort.system_first);
        assert_eq!(loaded.inventory.sort, Settings::default().inventory.sort);
        assert_eq!(loaded.inventory.received_sort, Settings::default().inventory.received_sort);
    }

    /// The windows and the bars have a scale each, and neither leaves the
    /// Preferences' range.
    #[test]
    fn the_two_interface_scales_stay_in_range() {
        let read = |file: serde_json::Value| serde_json::from_value::<Settings>(file).expect("read settings").sanitized();
        let fresh = Settings::default().sanitized();
        assert_eq!((fresh.ui_scale, fresh.bar_scale), (1.0, 1.0));
        let chosen = read(serde_json::json!({ "settings_version": SETTINGS_VERSION, "ui_scale": 1.4, "bar_scale": 0.9 }));
        assert_eq!((chosen.ui_scale, chosen.bar_scale), (1.4, 0.9));
        let wild = read(serde_json::json!({ "settings_version": SETTINGS_VERSION, "ui_scale": 9.0, "bar_scale": 0.1 }));
        assert_eq!((wild.ui_scale, wild.bar_scale), (2.0, 0.75));
        let mut lost = Settings {
            ui_scale: f32::NAN,
            bar_scale: f32::NAN,
            ..Settings::default()
        };
        lost = lost.sanitized();
        assert_eq!((lost.ui_scale, lost.bar_scale), (1.0, 1.0));
    }

    #[test]
    fn contacts_tab_is_shown_by_default_and_survives_reload() {
        assert!(Settings::default().show_contacts_tab);
        for show_contacts_tab in [false, true] {
            let original = Settings {
                show_contacts_tab,
                ..Settings::default()
            };
            let saved = serde_json::to_vec(&original).expect("serialize synthetic contacts preference");
            let loaded: Settings = serde_json::from_slice(&saved).expect("reload synthetic contacts preference");
            assert_eq!(loaded.sanitized().show_contacts_tab, show_contacts_tab);
        }
    }

    #[test]
    fn old_settings_follow_the_os_and_saved_language_and_privacy_survive() {
        let old: Settings = serde_json::from_str("{}").expect("synthetic old settings");
        assert_eq!(old.language, "default");
        assert!(old.language_is_public);
        for language in ["default", "en", "fr", "pt-BR"] {
            for public in [false, true] {
                let original = Settings {
                    language: language.into(),
                    language_is_public: public,
                    ..Settings::default()
                };
                let bytes = serde_json::to_vec(&original).expect("serialize synthetic language settings");
                let saved: Settings = serde_json::from_slice(&bytes).expect("read synthetic language settings");
                let saved = saved.sanitized();
                assert_eq!(saved.language, language);
                assert_eq!(saved.language_is_public, public);
            }
        }
    }

    #[test]
    fn fps_defaults_and_saved_preferences() {
        let defaults = Settings::default().sanitized();
        assert!(defaults.fps_cap);
        assert_eq!(defaults.fps_limit, 60);
        let missing: Settings = serde_json::from_str("{}").expect("synthetic settings without FPS preferences");
        let missing = missing.sanitized();
        assert!(missing.fps_cap);
        assert_eq!(missing.fps_limit, 60);
        for enabled in [false, true] {
            for limit in [30, 60, 120, 144, 500] {
                let original = Settings {
                    fps_cap: enabled,
                    fps_limit: limit,
                    background_fps_limit: 120,
                    ..Settings::default()
                };
                let bytes = serde_json::to_vec(&original).expect("serialize synthetic settings");
                let saved: Settings = serde_json::from_slice(&bytes).expect("read synthetic settings");
                let saved = saved.sanitized();
                assert_eq!(saved.fps_cap, enabled);
                assert_eq!(saved.fps_limit, limit);
                assert_eq!(saved.background_fps_limit, 120);
            }
        }
    }

    #[test]
    fn hud_primary_secondary_and_cleared_slots_survive_a_reload() {
        use crate::keybinds::{Binding, Mods};
        for slots in [
            [
                Some(Binding::captured(Input::key(KeyCode::KeyB), Mods::default())),
                Some(Binding::captured(Input::key(KeyCode::ControlRight), Mods::default())),
            ],
            [None, None],
        ] {
            let mut settings = Settings::default();
            for (slot, binding) in slots.iter().enumerate() {
                settings.keybinds.set(Action::HudDrag, slot, binding.clone());
            }
            let json = serde_json::to_value(&settings).expect("new settings");
            let loaded: Settings = serde_json::from_value(json).expect("saved settings");
            assert_eq!(loaded.sanitized().keybinds.get(Action::HudDrag), slots);
        }
    }

    /// A first launch opens the viewer window maximized; afterwards the
    /// window is what the user left.
    #[test]
    fn the_first_launch_window_is_maximized() {
        let state = |json: &str| {
            let file: serde_json::Value = serde_json::from_str(json).expect("synthetic settings");
            let (maximized, size) = saved_window_state(&file);
            (
                window_starts_maximized(maximized, size, false),
                window_starts_maximized(maximized, size, true),
            )
        };
        // no settings file (nothing read), a blank one, one without a word of the window
        assert!(window_starts_maximized(None, false, false));
        assert_eq!(state("{}"), (true, false));
        assert_eq!(state(r#"{"language":"fr","show_chat":true}"#), (true, false));
        // the state saved at exit
        assert_eq!(
            state(r#"{"window_width":1600,"window_height":900,"window_maximized":false}"#),
            (false, false)
        );
        assert_eq!(
            state(r#"{"window_width":1600,"window_height":900,"window_maximized":true}"#),
            (true, false)
        );
        // a size alone: forced by a script or a test
        assert_eq!(state(r#"{"window_width":1280,"window_height":720}"#), (false, false));
        // what a session writes always says both: a restored window stays restored
        let mut left = Settings::default();
        assert!(!left.window_maximized, "the default is the saved state of a restored window");
        left.window_width = 1280;
        let json = serde_json::to_string(&left).expect("serialize synthetic settings");
        assert_eq!(state(&json), (false, false));
        left.window_maximized = true;
        let json = serde_json::to_string(&left).expect("serialize synthetic settings");
        assert_eq!(state(&json), (true, false));
    }

    #[test]
    fn borderless_fullscreen_defaults_off_and_round_trips() {
        let defaults = Settings::default();
        assert!(!defaults.window_fullscreen);

        let path = scratch_settings_file();
        let settings = Settings {
            window_fullscreen: true,
            ..defaults
        };
        settings.save_to(&path);
        let loaded = Settings::load_from(&path);

        assert!(loaded.window_fullscreen);
        let _ = std::fs::remove_dir_all(path.parent().expect("settings directory"));
    }

    #[test]
    fn a_new_profile_starts_with_smaa_and_a_saved_choice_is_kept() {
        use aurora_render::AntiAliasing;
        let fresh: Settings = serde_json::from_str("{}").expect("synthetic empty settings");
        assert_eq!(fresh.sanitized().render_settings().aa, AntiAliasing::Smaa);
        let saved: Settings = serde_json::from_str(r#"{"antialiasing":3}"#).expect("synthetic saved settings");
        assert_eq!(saved.sanitized().render_settings().aa, AntiAliasing::Msaa(4));
    }

    #[test]
    fn first_launch_movement_defaults_survive_saving_and_loading() {
        let fresh = Settings::default().sanitized();
        let bytes = serde_json::to_vec(&fresh).expect("serialize synthetic settings");
        let saved: Settings = serde_json::from_slice(&bytes).expect("read synthetic settings");
        assert_eq!(saved.sanitized().keybinds, fresh.keybinds);
        for action in [Action::Forward, Action::Back, Action::Left, Action::Right] {
            assert!(fresh.keybinds.get(action)[1].is_some());
        }
    }

    #[test]
    fn existing_settings_do_not_gain_or_replace_movement_bindings() {
        let mut existing = Settings::default();
        for action in [Action::Forward, Action::Back, Action::Left, Action::Right] {
            existing.keybinds.set(action, 1, None);
        }
        existing.keybinds.set(
            Action::Forward,
            1,
            Some(crate::keybinds::Binding {
                input: Input::key(KeyCode::KeyT),
                ctrl: false,
                shift: false,
                alt: false,
            }),
        );
        let bytes = serde_json::to_vec(&existing).expect("serialize synthetic settings");
        let saved: Settings = serde_json::from_slice(&bytes).expect("read synthetic settings");
        assert_eq!(saved.sanitized().keybinds, existing.keybinds);
    }

    /// A new profile's letters follow the first layout reported, once
    /// (`KeyBindings::follow_layout_change`).
    #[test]
    fn a_new_profile_follows_the_reported_keyboard_layout_once() {
        let path = scratch_settings_file();
        let fresh = Settings::load_from(&path);
        assert!(fresh.defaults_follow_reported_layout);
        fresh.save_to(&path);
        let mut reopened = Settings::load_from(&path);
        assert!(
            reopened.defaults_follow_reported_layout,
            "a save before focus preserves pending defaults"
        );
        reopened.defaults_follow_reported_layout = false;
        reopened.save_to(&path);
        assert!(!Settings::load_from(&path).defaults_follow_reported_layout);
        assert!(
            read_back(&path).get("defaults_follow_reported_layout").is_none(),
            "only pending work is stored"
        );
    }

    /// The Legacy style, removed since, reads as Aurora's; a style chosen
    /// stays.
    #[test]
    fn a_removed_chat_style_reads_as_auroras() {
        assert_eq!(Settings::default().chat_style, ChatStyle::Aurora);
        let removed: ChatStyle = serde_json::from_str("\"Legacy\"").expect("a removed style");
        assert_eq!(removed, ChatStyle::Aurora);
        for style in [ChatStyle::Bubbles, ChatStyle::Compact] {
            let chosen = Settings {
                chat_style: style,
                ..Settings::default()
            };
            assert_eq!(chosen.sanitized().chat_style, style);
        }
    }

    #[test]
    fn a_voice_box_unticked_before_it_meant_voice_turns_voice_off() {
        // any version: an earlier build sharing the file can write it again
        for version in [30, SETTINGS_VERSION] {
            let mut old = Settings {
                settings_version: version,
                ..Settings::default()
            };
            old.audio.enabled[VOICE_CHANNEL] = false;
            let audio = old.sanitized().audio;
            assert!(!audio.voice_enabled);
            assert!(audio.enabled[VOICE_CHANNEL], "nothing else can tick this channel back on");
        }
        // ticked: voice stays as it was
        assert!(Settings::default().sanitized().audio.voice_enabled);
        // only the voice box repairs
        let mut music = Settings::default();
        music.audio.enabled[4] = false;
        let audio = music.sanitized().audio;
        assert!(audio.voice_enabled && !audio.enabled[4]);
    }

    #[test]
    fn the_voice_box_of_every_panel_is_the_voice_connection() {
        let mut audio = AudioSettings::default();
        *audio.channel_box(VOICE_CHANNEL) = false;
        assert!(!audio.voice_enabled && !audio.channel_on(VOICE_CHANNEL));
        assert!(audio.enabled[VOICE_CHANNEL], "the mixer channel keeps playing");
        *audio.channel_box(1) = false;
        assert!(!audio.enabled[1] && !audio.channel_on(1));
    }

    #[test]
    fn adaptive_texture_loading_defaults_to_automatic_and_keeps_explicit_choices() {
        let mut value = serde_json::to_value(Settings::default()).expect("settings JSON");
        value.as_object_mut().expect("object").remove("adaptive_texture_loading");
        let old: Settings = serde_json::from_value(value).expect("settings JSON");
        assert_eq!(old.sanitized().adaptive_texture_loading, 0);
        for (choice, expected) in [(0, 0), (1, 1), (2, 2), (3, 0)] {
            let settings = Settings {
                adaptive_texture_loading: choice,
                ..Settings::default()
            };
            let saved = serde_json::to_string(&settings).expect("settings JSON");
            let loaded: Settings = serde_json::from_str(&saved).expect("settings JSON");
            assert_eq!(loaded.sanitized().adaptive_texture_loading, expected);
        }
    }

    #[test]
    fn scenery_priority_and_avatar_loading_keep_old_defaults_and_save_independently() {
        let mut value = serde_json::to_value(Settings::default()).expect("settings JSON");
        let fields = value.as_object_mut().expect("object");
        fields.remove("prioritize_world_textures");
        fields.remove("avatar_loading_mode");
        let old: Settings = serde_json::from_value(value).expect("settings JSON");
        let old = old.sanitized();
        assert!(!old.prioritize_world_textures);
        assert_eq!(old.avatar_loading_mode, 0);

        for (mode, expected) in [(0, 0), (1, 1), (2, 2), (3, 0)] {
            let settings = Settings {
                prioritize_world_textures: true,
                adaptive_texture_loading: 2,
                avatar_loading_mode: mode,
                loading_avatars: 1,
                ..Settings::default()
            };
            let saved = serde_json::to_string(&settings).expect("settings JSON");
            let loaded: Settings = serde_json::from_str(&saved).expect("settings JSON");
            let loaded = loaded.sanitized();
            assert!(loaded.prioritize_world_textures);
            assert_eq!(loaded.adaptive_texture_loading, 2);
            assert_eq!(loaded.avatar_loading_mode, expected);
            assert_eq!(loaded.loading_avatars, 1);
        }
    }

    #[test]
    fn download_connections_stay_automatic_for_earlier_files() {
        assert_eq!(Settings::default().download_connections, DownloadConnections::Automatic);
        // a file written before the setting existed: automatic, the fast
        // adaptive pace unless an adapter known to drop is present
        let mut value = serde_json::to_value(Settings::default()).expect("settings JSON");
        value.as_object_mut().expect("object").remove("download_connections");
        let loaded: Settings = serde_json::from_value(value).expect("settings JSON");
        assert_eq!(loaded.download_connections, DownloadConnections::Automatic);
        // a choice made by hand is kept
        let limited = Settings {
            download_connections: DownloadConnections::Limited,
            ..Settings::default()
        };
        let saved = serde_json::to_string(&limited).expect("settings JSON");
        let loaded: Settings = serde_json::from_str(&saved).expect("settings JSON");
        assert_eq!(loaded.download_connections, DownloadConnections::Limited);
    }

    #[test]
    fn a_custom_number_of_downloads_is_kept_within_its_range() {
        // a file written before the choice existed
        let mut value = serde_json::to_value(Settings {
            download_connections: DownloadConnections::Limited,
            ..Settings::default()
        })
        .expect("settings JSON");
        value.as_object_mut().expect("object").remove("downloads_at_once");
        let loaded: Settings = serde_json::from_value(value).expect("settings JSON");
        let loaded = loaded.sanitized();
        assert_eq!(loaded.download_connections, DownloadConnections::Limited);
        assert_eq!(loaded.downloads_at_once, 24);

        for (saved, kept) in [(0, 2), (2, 2), (60, 60), (192, 192), (5000, 192)] {
            let json = serde_json::to_string(&Settings {
                download_connections: DownloadConnections::Custom,
                downloads_at_once: saved,
                ..Settings::default()
            })
            .expect("settings JSON");
            let loaded: Settings = serde_json::from_str(&json).expect("settings JSON");
            let loaded = loaded.sanitized();
            assert_eq!(loaded.download_connections, DownloadConnections::Custom);
            assert_eq!(loaded.downloads_at_once, kept, "{saved}");
        }
    }

    /// What an Aurora without the Custom choice does with it: a choice this
    /// build does not know stands for it. Only that choice is lost.
    #[test]
    fn an_unknown_download_choice_costs_only_itself() {
        let path = scratch_settings_file();
        let mut file = serde_json::to_value(Settings {
            draw_distance: 180.0,
            bandwidth_kbps: 1500,
            ..Settings::default()
        })
        .expect("synthetic settings");
        file["download_connections"] = serde_json::json!("SomethingLater");
        std::fs::write(&path, serde_json::to_vec(&file).expect("serialize")).expect("write");
        let (s, newer) = Settings::read_document(file, &path).expect("readable settings");
        let s = s.finished(newer);
        assert_eq!(s.download_connections, DownloadConnections::Automatic);
        assert_eq!((s.draw_distance, s.bandwidth_kbps), (180.0, 1500));
        assert!(crate::tolerant::backup_path(&path).exists(), "the file is kept aside");
        let _ = std::fs::remove_dir_all(path.parent().expect("settings directory"));
    }

    #[test]
    fn a_snooze_is_15_minutes_by_default_and_has_a_ceiling() {
        let read = |file: serde_json::Value| serde_json::from_value::<Settings>(file).expect("read settings").sanitized();
        assert_eq!(Settings::default().group_snooze_minutes, 15);
        let huge = read(serde_json::json!({ "group_snooze_minutes": u32::MAX }));
        assert_eq!(huge.group_snooze_minutes, GROUP_SNOOZE_MAX_MINUTES);
    }

    fn scratch_settings_file() -> PathBuf {
        let dir = unit_test_root()
            .expect("unit test root")
            .join("forward-compat")
            .join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&dir).expect("scratch folder");
        dir.join("settings.json")
    }

    /// A settings write refused (a file stands where the folder should be)
    /// keeps the latest state owed, the file left as it was; once the
    /// folder is free, the retry writes that latest state, and so does the
    /// last try when the viewer closes. A save blocked
    /// (settings.json unreadable at start) owes nothing.
    #[test]
    fn a_refused_settings_write_is_kept_and_written_later() {
        static OWED: crate::save_retry::OwedFiles = crate::save_retry::OwedFiles::new("aurora-test-settings-retry", "settings");
        let dir = scratch_settings_file().parent().expect("scratch folder").to_owned();
        let folder = dir.join("profile");
        std::fs::write(&folder, b"in the way").expect("blocker");
        let path = folder.join("settings.json");
        let older = Settings {
            glow: false,
            ..Settings::default()
        };
        let newer = Settings {
            glow: true,
            draw_distance: 96.0,
            ..Settings::default()
        };
        older.to_saved().write_owed(&OWED, &path);
        newer.to_saved().write_owed(&OWED, &path);
        assert!(!path.exists(), "nothing written while refused");
        let owed = OWED.owed(&path).expect("kept owed");
        assert_eq!(Some(owed), newer.to_saved().saved_bytes(), "the latest state only");
        std::fs::remove_file(&folder).expect("blocker removed");
        OWED.retry_now();
        assert_eq!(OWED.owed(&path), None, "nothing owed once written");
        let read = Settings::load_from(&path);
        assert!(read.glow);
        assert_eq!(read.draw_distance, 96.0);
        // refused again: the viewer closing tries it once more
        std::fs::remove_file(&path).expect("file removed");
        std::fs::remove_dir(&folder).expect("folder removed");
        std::fs::write(&folder, b"in the way").expect("blocker");
        older.to_saved().write_owed(&OWED, &path);
        assert!(OWED.owed(&path).is_some());
        std::fs::remove_file(&folder).expect("blocker removed");
        assert!(finish_owed(&OWED, std::time::Duration::from_secs(10)), "ended within the bound");
        assert_eq!(OWED.owed(&path), None, "written at exit");
        assert!(!Settings::load_from(&path).glow);
        // blocked: nothing to write, nothing owed
        let blocked_path = dir.join("blocked").join("settings.json");
        Settings {
            save_blocked: true,
            ..Settings::default()
        }
        .write_owed(&OWED, &blocked_path);
        assert_eq!(OWED.owed(&blocked_path), None);
        assert!(!blocked_path.exists());
        OWED.finish();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The old 2FA value waiting for the credential store reaches the file
    /// through the viewer's own write (`save`'s `write_owed`), and a refused
    /// write keeps it in the bytes owed, so the retry and the last try at
    /// exit write it too.
    #[test]
    fn the_old_2fa_value_reaches_the_file_through_an_owed_write() {
        static OWED: crate::save_retry::OwedFiles = crate::save_retry::OwedFiles::new("aurora-test-settings-mfa-retry", "settings");
        let dir = scratch_settings_file().parent().expect("scratch folder").to_owned();
        let settings = Settings {
            mfa_hash: "synthetic-legacy-authorization".into(),
            ..Settings::default()
        };
        // written at once
        let path = dir.join("settings.json");
        settings.to_saved().write_owed(&OWED, &path);
        assert_eq!(OWED.owed(&path), None);
        assert_eq!(Settings::load_from(&path).mfa_hash, "synthetic-legacy-authorization");
        // refused, then written by the last try at exit
        let folder = dir.join("profile");
        std::fs::write(&folder, b"in the way").expect("blocker");
        let refused = folder.join("settings.json");
        settings.to_saved().write_owed(&OWED, &refused);
        let owed = OWED.owed(&refused).expect("kept owed");
        assert!(String::from_utf8_lossy(&owed).contains("synthetic-legacy-authorization"));
        std::fs::remove_file(&folder).expect("blocker removed");
        assert!(finish_owed(&OWED, std::time::Duration::from_secs(10)), "ended within the bound");
        assert_eq!(Settings::load_from(&refused).mfa_hash, "synthetic-legacy-authorization");
        OWED.finish();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn glow_off_survives_saving_and_loading_settings() {
        let path = scratch_settings_file();
        let settings = Settings {
            glow: false,
            ..Settings::default()
        };

        settings.save_to(&path);
        let loaded = Settings::load_from(&path);

        assert!(!loaded.glow);
        let _ = std::fs::remove_dir_all(path.parent().expect("settings directory"));
    }

    #[test]
    fn camera_follow_body_part_off_survives_saving_and_loading_settings() {
        // #5166: Head chosen, saved, then Disabled again: the next start
        // must read Disabled.
        let path = scratch_settings_file();
        let mut settings = Settings::default();
        settings.camera.third_person_follow_joint = Some(crate::camera::CameraFollowJoint::Head);
        settings.save_to(&path);
        let mut loaded = Settings::load_from(&path);
        assert_eq!(
            loaded.camera.third_person_follow_joint,
            Some(crate::camera::CameraFollowJoint::Head)
        );
        loaded.camera.third_person_follow_joint = None;
        loaded.save_to(&path);
        let reopened = Settings::load_from(&path);
        assert_eq!(reopened.camera.third_person_follow_joint, None, "{}", read_back(&path)["camera"]);
        let _ = std::fs::remove_dir_all(path.parent().expect("settings directory"));
    }

    fn read_back(path: &Path) -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(path).expect("saved settings")).expect("saved JSON")
    }

    /// The file an older build sees after a newer one: a shortcut, a choice
    /// and an option it does not know, under a higher version.
    fn file_from_a_newer_build() -> serde_json::Value {
        let mut file = serde_json::to_value(Settings {
            draw_distance: 200.0,
            username: "Someone Resident".into(),
            remember_username: true,
            ..Settings::default()
        })
        .expect("synthetic settings");
        file["settings_version"] = serde_json::json!(SETTINGS_VERSION + 5);
        file["future_option"] = serde_json::json!({ "x": 1 });
        file["chat_style"] = serde_json::json!("Cards");
        file["keybinds"]["map"]
            .as_array_mut()
            .expect("shortcut table")
            .push(serde_json::json!(["FutureAction", [null, null]]));
        file
    }

    #[test]
    fn a_newer_builds_file_keeps_everything_else_and_loses_nothing_on_save() {
        let path = scratch_settings_file();
        let file = file_from_a_newer_build();
        std::fs::write(&path, serde_json::to_vec(&file).expect("serialize")).expect("write");
        let (s, newer) = Settings::read_document(file, &path).expect("readable settings");
        let s = s.finished(newer);
        // only what is not understood falls back to its default
        assert_eq!(s.draw_distance, 200.0);
        assert_eq!(s.username, "Someone Resident");
        assert_eq!(s.chat_style, ChatStyle::Aurora);
        assert_eq!(s.keybinds, Settings::default().keybinds);
        assert!(crate::tolerant::backup_path(&path).exists(), "the newer file is kept aside");
        // saved unchanged: the newer build finds its own values again
        s.save_to(&path);
        let written = read_back(&path);
        assert_eq!(written["future_option"], serde_json::json!({ "x": 1 }));
        assert_eq!(written["chat_style"], "Cards");
        assert_eq!(written["settings_version"], SETTINGS_VERSION + 5);
        assert!(
            written["keybinds"]["map"]
                .as_array()
                .expect("map")
                .iter()
                .any(|e| e[0] == "FutureAction"),
            "the newer shortcut is still saved"
        );
        assert_eq!(written["draw_distance"], 200.0);
        // what is changed here is written, and the unknown option still stays
        let mut changed = s.clone();
        changed.draw_distance = 128.0;
        changed.chat_style = ChatStyle::Compact;
        changed.save_to(&path);
        let written = read_back(&path);
        assert_eq!(written["draw_distance"], 128.0);
        assert_eq!(written["chat_style"], "Compact");
        assert_eq!(written["future_option"], serde_json::json!({ "x": 1 }));
        // read again here: the change stays, the newer values are still kept
        let (again, newer) = Settings::read_document(written, &path).expect("readable settings");
        assert_eq!(again.chat_style, ChatStyle::Compact);
        assert_eq!(again.draw_distance, 128.0);
        assert!(newer.is_some());
    }

    #[test]
    fn an_unreadable_value_in_a_current_file_costs_only_that_value() {
        let path = scratch_settings_file();
        let mut file = serde_json::to_value(Settings {
            draw_distance: 180.0,
            ..Settings::default()
        })
        .expect("synthetic settings");
        file["chat_style"] = serde_json::json!(42);
        file["former_key"] = serde_json::json!(true);
        std::fs::write(&path, serde_json::to_vec(&file).expect("serialize")).expect("write");
        let (s, newer) = Settings::read_document(file, &path).expect("readable settings");
        assert!(newer.is_none(), "same version: nothing to keep on save");
        let s = s.finished(newer);
        assert_eq!(s.draw_distance, 180.0);
        assert_eq!(s.chat_style, ChatStyle::Aurora);
        assert!(crate::tolerant::backup_path(&path).exists(), "the damaged file is kept aside");
        s.save_to(&path);
        let written = read_back(&path);
        // a key no build writes any more is not carried forward
        assert!(written.get("former_key").is_none());
        assert_eq!(written["settings_version"], SETTINGS_VERSION);
    }

    #[test]
    fn the_logical_resolution_follows_the_scale_factor() {
        assert_eq!(super::auto_render_scale(1.0), 100);
        assert_eq!(super::auto_render_scale(1.25), 80);
        assert_eq!(super::auto_render_scale(1.5), 67);
        assert_eq!(super::auto_render_scale(2.0), 50);
        // beyond 2×, the setting's floor
        assert_eq!(super::auto_render_scale(3.0), 50);
        // no display reading: native, like the former default
        assert_eq!(super::auto_render_scale(0.0), 100);
        assert_eq!(super::auto_render_scale(-1.0), 100);
        assert_eq!(super::auto_render_scale(f64::NAN), 100);
        assert_eq!(super::auto_render_scale(f64::INFINITY), 100);
    }

    #[test]
    fn a_new_profile_matches_the_display_on_macos_only() {
        let new = Settings::default();
        assert_eq!(new.render_scale_auto, cfg!(target_os = "macos"));
        assert_eq!(new.sanitized().render_scale_auto, cfg!(target_os = "macos"));
    }
}
