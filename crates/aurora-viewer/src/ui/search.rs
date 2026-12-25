// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/fsfloatersearch.cpp, newview/fsfloatersearch.h
//     Copyright (C) 2012, Cinder Roxley
//     originally LGPL 2.1 only
//   newview/llavataractions.cpp, newview/llavataractions.h,
//   newview/llgroupactions.cpp, newview/llgroupactions.h,
//   newview/llpaneleventinfo.cpp, newview/llpaneleventinfo.h,
//   llinventory/llparcel.cpp, llinventory/llparcel.h,
//   llui/llscrolllistctrl.cpp, llui/llscrolllistctrl.h,
//   newview/llviewermedia.cpp, newview/llviewermedia.h
//     Copyright (C) 2010-2025, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! "Search": Firestorm's legacy search floater (FSFloaterSearch,
//! indra/newview/fsfloatersearch.cpp, floater_fs_search.xml and
//! panel_fs_search_legacy_*.xml, originally LGPL 2.1) drawn the Aurora way:
//! one window with the tabs People, Groups, Places, Land Sales,
//! Events, Classifieds and Web. Each directory tab has its form (the fields
//! `find()` reads), the result list with sortable headers, the count and the
//! page buttons, and the details of the selected row (`search/details.rs`);
//! the web tab hosts the search page in the embedded browser
//! (FSPanelSearchWeb).
//!
//! The window only reads the world: what it asks for comes back as
//! [`SearchAction`]s. State and rules: `world/search.rs`. The window
//! itself, one field and the details beside rich rows, is
//! `search/aurora.rs`.

mod aurora;
mod aurora_details;
#[cfg(test)]
mod aurora_tests;
mod details;

use super::place_details::Ctx;
use super::web_view::WebView;
use super::widgets::{self, ActionKind, Floater};
use crate::settings::ClockZone;
use crate::theme::Palette;
use crate::world::search::{Key, Request, SearchSettings, Status, Tab, Value};
use aurora_net::search::{LandSort, PLACE_CATEGORY_ANY};
use egui::{Rect, RichText, Sense, Vec2};
use glam::DVec3;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// Id of the window (layout, raise, demo placement).
pub const WINDOW: &str = "search";

/// The size the window opens with: room for the list beside the details
/// (floater_fs_search.xml opens at 780 x 590, with a smaller font).
const DEFAULT_SIZE: Vec2 = Vec2::new(900.0, 600.0);
const MIN_SIZE: Vec2 = Vec2::new(720.0, 440.0);

/// The window before the user moves or resizes it: in the middle of the
/// work area (`layout::work_area`; floater_fs_search.xml is "centered"),
/// with the gap of the first launch windows to the bars in a low viewer
/// window. It stands over the middle of the screen, which those windows
/// leave free: each of them stays visible beside it, down to 1280 x 720.
pub(crate) fn default_rect(work: Rect) -> Rect {
    let room = work.size() - Vec2::splat(2.0 * super::layout::GAP);
    let size = DEFAULT_SIZE.min(room).max(MIN_SIZE);
    Rect::from_min_size((work.center() - size * 0.5).round(), size)
}

/// What the window asks the app to do.
#[derive(Clone)]
pub enum SearchAction {
    /// onBtnFind of a tab.
    Find(Request),
    /// onBtnNext (true) / onBtnBack.
    Page(Tab, bool),
    /// A row was clicked (onSelectItem).
    Select(Tab, Key),
    PlacesSort(crate::world::search::web_places::Sort),
    WebPlaceTeleport(Key),
    WebPlaceMap(Key),
    /// onBtnTeleport: teleportViaLocation + trackLocation, then
    /// FSLegacySearchActionOnTeleport.
    Teleport(DVec3),
    /// onBtnMap: trackLocation and the world map.
    ShowOnMap(DVec3),
    /// Ask for a group's profile for a visible row or an explicit refresh.
    RefreshGroup(Uuid),
    /// LLGroupActions::join: use the group's fee and limit confirmation.
    JoinGroup(Uuid),
    /// The saved choices changed.
    SettingsChanged,
    /// A row of Aurora's window shows a parcel (place, land sale) whose
    /// snapshot and region it does not have yet: ParcelInfoRequest.
    WantParcel(Uuid),
    /// The same for a classified: ClassifiedInfoRequest.
    WantClassified(Uuid),
}

/// What the web tab needs from the app.
pub struct WebEnv<'a> {
    pub paths: Option<&'a aurora_media::PluginPaths>,
    pub browser: &'a aurora_media::BrowserSettings,
    /// The OpenID cookie of the session, given to the browser before its
    /// first page like LLViewerMedia::getOpenIDCookie does for the search
    /// floater's "webbrowser"; the browser only sends it to its own domain.
    pub cookie: Option<&'a aurora_media::Cookie>,
    /// The search page of the grid, None when it has none (or offline). On a
    /// grid it carries the session id (`sid`): loaded, never shown.
    pub home: Option<String>,
    /// The session id to keep out of every address shown or handed over.
    pub session: Option<Uuid>,
    /// The grid's search page is opened without the session (beta grid):
    /// said in the tab, so that the user knows why the page ignores them.
    pub anonymous: bool,
}

/// The address of the web tab's field: the page's, without the session.
fn shown_address(location: &str, session: Option<Uuid>) -> String {
    crate::world::search::without_session(location, session)
}

/// What "Open in browser" opens: the page shown, or the search
/// page, as an anonymous address (the system browser never gets the
/// session).
fn external_address(location: &str, home: &str, session: Option<Uuid>) -> String {
    let url = if location.is_empty() { home } else { location };
    crate::world::search::without_session(url, session)
}

pub struct SearchUi {
    tab: usize,
    /// The saved tab was restored (once per run).
    restored: bool,
    /// The text typed in each directory tab.
    texts: [String; 6],
    places_category: i8,
    events_category: u32,
    classifieds_category: u32,
    land_sort: LandSort,
    land_ascending: bool,
    land_price: String,
    /// "events_search_mode": by date instead of current and upcoming.
    events_by_day: bool,
    /// mDay: days from today.
    events_day: i32,
    /// Give the keyboard to the tab's search field (window or tab opened).
    focus: bool,
    /// The window was shown on the previous frame.
    was_open: bool,
    web: WebView,
    /// The address being typed in the web tab (None: follows the page).
    web_edit: Option<String>,
    /// The search page the browser was started on: another one (a new
    /// session) is loaded in its place.
    web_home: String,
    /// Profile pictures of the residents shown.
    pub wanted_pics: HashSet<Uuid>,
    /// Aurora's window: its field, type and selection.
    aurora: aurora::Aurora,
}

impl Default for SearchUi {
    fn default() -> Self {
        SearchUi {
            tab: 0,
            restored: false,
            texts: Default::default(),
            places_category: PLACE_CATEGORY_ANY,
            events_category: 0,
            classifieds_category: 0,
            land_sort: LandSort::Name,
            land_ascending: false,
            // the price box is ticked by default and limits to 0 L$: the
            // released Firestorm shows that 0 (its sources leave "edit_price"
            // empty, which sends the same 0); an empty field would read as
            // "no limit"
            land_price: "0".into(),
            events_by_day: false,
            events_day: 0,
            focus: true,
            was_open: false,
            // the search page is loaded with the session: nothing of it
            // stays in the shared browser cache
            web: WebView::private(crate::settings::cache_dir().join(crate::media::private_profile::ROOT)),
            web_edit: None,
            web_home: String::new(),
            wanted_pics: HashSet::new(),
            aurora: aurora::Aurora::default(),
        }
    }
}

/// LLParcel::ECategory of a places search, in Firestorm's order
/// (C_LINDEN..C_RENTAL), after "all categories".
fn place_categories() -> [(i8, &'static str); 15] {
    [
        (PLACE_CATEGORY_ANY, aurora_i18n::tr!("search-all-categories")),
        (1, aurora_i18n::tr!("search-place-linden")),
        (2, aurora_i18n::tr!("common-adult")),
        (3, aurora_i18n::tr!("search-place-arts")),
        (4, aurora_i18n::tr!("search-place-business")),
        (5, aurora_i18n::tr!("search-place-educational")),
        (6, aurora_i18n::tr!("search-place-gaming")),
        (7, aurora_i18n::tr!("search-place-hangout")),
        (8, aurora_i18n::tr!("search-place-newcomer")),
        (9, aurora_i18n::tr!("search-place-parks")),
        (10, aurora_i18n::tr!("search-place-residential")),
        (11, aurora_i18n::tr!("search-place-shopping")),
        (12, aurora_i18n::tr!("search-place-stage")),
        (13, aurora_i18n::tr!("search-place-other")),
        (14, aurora_i18n::tr!("search-place-rental")),
    ]
}

fn web_sort_combo(ui: &mut egui::Ui, id: &str, search: &crate::world::search::Search, actions: &mut Vec<SearchAction>) {
    use crate::world::search::web_places::Sort;
    let fallback = search.web_places_fell_back();
    let mut sort = if fallback {
        Sort::TrafficDescending
    } else {
        search.web_places_sort()
    };
    let items = [
        (Sort::Relevance, aurora_i18n::tr!("search-places-relevance")),
        (Sort::TrafficDescending, aurora_i18n::tr!("search-places-traffic-desc")),
        (Sort::NameAscending, aurora_i18n::tr!("search-places-name-asc")),
        (Sort::NameDescending, aurora_i18n::tr!("search-places-name-desc")),
    ];
    ui.add_enabled_ui(!fallback, |ui| {
        if combo(ui, id, &mut sort, &items, 170.0) {
            actions.push(SearchAction::PlacesSort(sort));
        }
    });
}

fn web_place_rating(place: &crate::world::search::web_places::Place) -> &'static str {
    match place.maturity {
        'a' => aurora_i18n::tr!("common-adult"),
        'm' => aurora_i18n::tr!("common-moderate"),
        _ => aurora_i18n::tr!("common-general"),
    }
}

fn web_place_location(world: &crate::world::World, place: &crate::world::search::web_places::Place) -> String {
    let Some(location) = crate::slurl::parse(&place.teleport) else {
        return String::new();
    };
    if world.rlva_hides_region(&location.region) {
        return aurora_i18n::tr!("rlva-hidden-region").to_owned();
    }
    format!(
        "{} ({:.0}, {:.0}, {:.0})",
        location.region, location.pos.x, location.pos.y, location.pos.z
    )
}

fn web_place_details(ui: &mut egui::Ui, c: &mut Ctx, key: Key, actions: &mut Vec<SearchAction>) -> bool {
    let Some(place) = c.world.search.list(Tab::Places).and_then(|list| list.web_results.get(&key)) else {
        return false;
    };
    let p = c.p;
    ui.horizontal_wrapped(|ui| {
        if widgets::action_button(
            ui,
            p,
            "location-filled",
            aurora_i18n::tr!("common-teleport"),
            ActionKind::Primary,
            Vec2::new(0.0, 26.0),
        )
        .clicked()
        {
            actions.push(SearchAction::WebPlaceTeleport(key));
        }
        if widgets::action_button_if(
            ui,
            p,
            "map",
            aurora_i18n::tr!("common-map"),
            ActionKind::Flat,
            Vec2::new(0.0, 26.0),
            !c.world.rlva.has("showworldmap"),
        )
        .clicked()
        {
            actions.push(SearchAction::WebPlaceMap(key));
        }
    });
    crate::ui::scroll_area::ScrollArea::vertical()
        .id_salt(("web-place-details", key))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if let Key::Id(id) = key
                && let Some(snapshot) = c.world.profiles.parcels.get(&id).map(|d| d.snapshot).filter(|id| !id.is_nil())
            {
                c.wanted_images.insert(snapshot);
                let width = ui.available_width();
                let (rect, _) = ui.allocate_exact_size(Vec2::new(width, width * 0.56), Sense::hover());
                super::place_card::picture(ui, p, c.images.get(&snapshot), rect, 36.0);
            }
            ui.label(RichText::new(&place.name).size(18.0).color(p.ink));
            ui.label(RichText::new(web_place_location(c.world, place)).color(p.muted));
            ui.horizontal(|ui| {
                widgets::maturity_badge(ui, p, web_place_rating(place), 16.0);
                ui.label(web_place_rating(place));
            });
            if let Some(traffic) = place.traffic {
                ui.label(format!("{}: {}", aurora_i18n::tr!("search-col-traffic"), traffic));
            }
            if let Some(description) = &place.description {
                ui.label(description);
            }
        });
    true
}

/// "events_category" of panel_fs_search_legacy_events.xml (value, label).
fn event_categories() -> [(u32, &'static str); 13] {
    [
        (0, aurora_i18n::tr!("search-all-categories")),
        (18, aurora_i18n::tr!("search-event-discussion")),
        (19, aurora_i18n::tr!("search-event-sports")),
        (30, aurora_i18n::tr!("search-event-dj")),
        (20, aurora_i18n::tr!("search-event-music")),
        (22, aurora_i18n::tr!("search-event-commercial")),
        (23, aurora_i18n::tr!("search-event-nightlife")),
        (24, aurora_i18n::tr!("search-event-games")),
        (25, aurora_i18n::tr!("search-event-pageants")),
        (26, aurora_i18n::tr!("search-event-education")),
        (27, aurora_i18n::tr!("search-event-arts")),
        (28, aurora_i18n::tr!("search-event-charity")),
        (29, aurora_i18n::tr!("search-event-misc")),
    ]
}

/// Prefer EventInfoReply's precise start. The directory row can still supply
/// it while details load, or when a grid omits DateUTC from its reply.
fn event_start(exact: u32, listed: Option<&Value>) -> Option<i64> {
    match (exact, listed) {
        (1.., _) => Some(i64::from(exact)),
        (_, Some(Value::Dated { unix, .. })) if *unix != 0 => Some(i64::from(*unix)),
        _ => None,
    }
}

/// The directory queries Pacific calendar days. Advancing the calendar uses
/// today's offset; recomputing it 24 hours later could skip or repeat a date.
fn directory_day(now: i64, days: i32) -> (usize, i64, usize) {
    let now = super::bars::clock::clock_timestamp(ClockZone::Slt, now);
    let offset = super::bars::clock::offset(ClockZone::Slt, now);
    let (_, month, day, weekday, ..) = super::land::parts_at(now + i64::from(days) * 86_400, offset);
    (month, day, weekday)
}

/// The date parts of an event's start in `zone` (`land::slt_parts`'s
/// order): the clock's choice of SLT or local time (#1754).
pub(crate) fn event_parts(unix: i64, zone: ClockZone) -> (i64, usize, i64, usize, i64, i64, i64) {
    super::land::parts_at(unix, super::bars::clock::offset(zone, unix))
}

/// An event's date as the list and the details write it. In SLT, the
/// directory's own text ("11/04 14:00"), as the Legacy Viewer shows it
/// (FSPanelSearchEvents' "date" column, LLPanelEventInfo's mTimeStr). In
/// local time, the same "MM/DD HH:MM" worked out from the event's UTC time,
/// with the zone ("11/04 23:00 CET"): the Legacy Viewer's clock has no
/// local time, Aurora's events follow Aurora's clock. Without a time, the
/// directory's text.
pub(crate) fn event_date_text(server: &str, unix: i64, zone: ClockZone) -> String {
    if zone == ClockZone::Slt || unix <= 0 {
        return server.to_owned();
    }
    let offset = super::bars::clock::offset(zone, unix);
    zoned_date_text(unix, offset, &super::bars::clock::zone_name(zone, unix))
}

/// The hours of an event in `zone`: "16:00–17:00", the start alone
/// without a duration, and "(+1)" after an end on a later day
/// ("23:00–01:00 (+1)"). The end takes the zone's offset at its own time,
/// so an event over a daylight saving switch ends at the hour the clock
/// will then show.
pub(crate) fn event_hours(start: i64, minutes: u32, zone: ClockZone) -> String {
    event_hours_at(start, minutes, |t| super::bars::clock::offset(zone, t))
}

/// `event_hours` with the zone's offset at a time.
fn event_hours_at(start: i64, minutes: u32, offset: impl Fn(i64) -> i64) -> String {
    let at = |t: i64| {
        let local = t + offset(t);
        (local.div_euclid(86400), (local.rem_euclid(86400)) / 60)
    };
    let (day, from) = at(start);
    let first = format!("{:02}:{:02}", from / 60, from % 60);
    if minutes == 0 {
        return first;
    }
    let (end_day, to) = at(start + i64::from(minutes) * 60);
    let range = format!("{first}–{:02}:{:02}", to / 60, to % 60);
    match end_day - day {
        0 => range,
        days => format!("{range} (+{days})"),
    }
}

/// A local range can start and finish on opposite sides of a clock change.
fn event_zone_range(start: i64, minutes: u32, name: impl Fn(i64) -> String) -> String {
    let from = name(start);
    if minutes == 0 {
        return from;
    }
    let to = name(start + i64::from(minutes) * 60);
    if from == to {
        from
    } else {
        aurora_i18n::tr!("search-event-zone-range", from = from.as_str(), to = to.as_str())
    }
}

/// "MM/DD HH:MM <zone>" at `offset` seconds from UTC.
fn zoned_date_text(unix: i64, offset: i64, zone: &str) -> String {
    let (_, month, day, _, hour, minute, _) = super::land::parts_at(unix, offset);
    format!("{month:02}/{day:02} {hour:02}:{minute:02} {zone}")
}

/// The comment of an empty list (LLScrollListCtrl::setCommentText).
fn status_text(status: &Status) -> String {
    match status {
        Status::Idle | Status::Found => aurora_i18n::tr!("search-no-results").to_owned(),
        Status::Searching => aurora_i18n::tr!("search-searching").to_owned(),
        Status::NotFound(text) => aurora_i18n::tr!("search-not-found", text = text.to_string()),
        Status::TooShort => aurora_i18n::tr!("search-too-short").to_owned(),
        Status::Banned => aurora_i18n::tr!("search-banned").to_owned(),
        Status::Disabled => aurora_i18n::tr!("search-disabled").to_owned(),
        Status::NoDateOffset => aurora_i18n::tr!("search-no-date-offset").to_owned(),
        Status::NoCategory => aurora_i18n::tr!("search-no-event-category").to_owned(),
        Status::NoQuery => aurora_i18n::tr!("search-no-query").to_owned(),
        Status::NoContent => aurora_i18n::tr!("search-no-content").to_owned(),
    }
}

/// A drop-down list of (value, label); true when the choice changed.
fn combo<T: Copy + PartialEq>(ui: &mut egui::Ui, id: &str, value: &mut T, items: &[(T, &str)], width: f32) -> bool {
    let current = items.iter().find(|i| i.0 == *value).map_or("", |i| i.1);
    let mut changed = false;
    egui::ComboBox::from_id_salt(id)
        .selected_text(current)
        .width(width)
        .show_ui(ui, |ui| {
            for (v, label) in items {
                if ui.selectable_label(*v == *value, *label).clicked() && *v != *value {
                    *value = *v;
                    changed = true;
                }
            }
        });
    changed
}

/// Seconds since the Unix epoch.
fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

impl SearchUi {
    /// Open on a tab (FSFloaterSearch::onOpen with a "tab" key, demo).
    pub fn open_tab(&mut self, tab: Tab) {
        self.tab = tab.index();
        self.restored = true;
        self.focus = true;
        self.aurora.open(aurora::Kind::of(tab));
    }

    /// Aurora's window on its "All" chip (demo).
    pub fn open_all(&mut self) {
        self.aurora.open(aurora::Kind::All);
        self.focus = true;
    }

    pub fn tab(&self) -> Tab {
        Tab::from_index(self.tab)
    }

    /// The web page that has the keyboard, if any.
    pub fn web_has_focus(&self) -> bool {
        self.tab() == Tab::Web && self.web.focused && self.web.running()
    }

    /// The web page that has the keyboard, if any.
    pub fn focused_web(&mut self) -> Option<&mut WebView> {
        (self.tab() == Tab::Web && self.web.focused && self.web.running()).then_some(&mut self.web)
    }

    /// Demo: the text typed in the tab's field (the price field of the land
    /// sales, which have no search field).
    pub fn set_text(&mut self, tab: Tab, text: &str) {
        self.aurora.text = text.to_owned();
        if tab == Tab::Land {
            self.land_price = text.to_owned();
        } else if let Some(t) = tab.list_index().and_then(|i| self.texts.get_mut(i)) {
            *t = text.to_owned();
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        c: &mut Ctx,
        pics: &HashMap<Uuid, egui::TextureHandle>,
        settings: &mut SearchSettings,
        web: &WebEnv,
        open: &mut bool,
    ) -> Vec<SearchAction> {
        let mut actions = Vec::new();
        if !*open {
            // the browser does not run behind a closed window
            if self.web.running() {
                self.web.close();
            }
            self.was_open = false;
            return actions;
        }
        // focusDefaultElement: the keyboard goes to the search field
        if !std::mem::replace(&mut self.was_open, true) {
            self.focus = true;
        }
        if !std::mem::replace(&mut self.restored, true) {
            self.tab = (settings.last_tab as usize).min(Tab::ALL.len() - 1);
        }
        let p = c.p;
        let default = default_rect(super::layout::work_area(ctx));
        let mut floater = Floater::new(WINDOW, aurora_i18n::tr!("search-title"), default.min, default.size());
        floater.min_size = MIN_SIZE;
        floater.show(ctx, p, open, |ui| {
            self.aurora_body(ui, c, pics, settings, web, &mut actions);
        });
        actions
    }

    /// The web tab: back, forward, reload, home, the address and the page.
    fn web_tab(&mut self, ui: &mut egui::Ui, p: &Palette, env: &WebEnv) {
        let Some(home) = env.home.as_deref() else {
            ui.add_space(24.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(aurora_i18n::tr!("search-web-unavailable")).size(12.5).color(p.muted));
            });
            return;
        };
        // loadURL(SearchQuery()): the search page at once. Firestorm loads it
        // each time the floater opens, whatever the tab; Aurora waits for the
        // web tab to be shown (no browser and no request before that). A page
        // of an earlier session is replaced.
        if self.web_home != home {
            self.web_home = home.to_owned();
            self.web_edit = None;
            self.web.navigate_again(home);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let running = self.web.running();
            if widgets::icon_button(ui, p, "arrow-left", aurora_i18n::tr!("search-web-back"), running) {
                self.web.back();
            }
            if widgets::icon_button(ui, p, "arrow-right", aurora_i18n::tr!("search-web-forward"), running) {
                self.web.forward();
            }
            if widgets::icon_button(ui, p, "reload", aurora_i18n::tr!("search-web-reload"), running) {
                self.web.reload();
            }
            if widgets::icon_button(ui, p, "home-filled", aurora_i18n::tr!("search-web-home"), true) {
                self.web_edit = None;
                self.web.navigate_again(home);
            }
            let external = Vec2::new(0.0, 22.0);
            let label = aurora_i18n::tr!("search-web-open-external");
            let reserve = ui
                .painter()
                .layout_no_wrap(label.to_owned(), egui::FontId::proportional(12.5), p.ink)
                .size()
                .x
                + 62.0;
            // the address follows the page until it is edited; the session
            // id of the search page is never part of what is shown
            let mut address = self
                .web_edit
                .clone()
                .unwrap_or_else(|| shown_address(&self.web.location, env.session));
            let field = ui.add(
                egui::TextEdit::singleline(&mut address)
                    .desired_width((ui.available_width() - reserve).max(120.0))
                    .font(egui::FontId::proportional(12.0)),
            );
            if field.changed() {
                self.web_edit = Some(address.clone());
            }
            if field.lost_focus() {
                if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    let url = address.trim();
                    // only web pages, as the links of the chat
                    if url.starts_with("https://") || url.starts_with("http://") {
                        self.web.navigate_again(url);
                    }
                }
                self.web_edit = None;
            }
            if widgets::action_button(ui, p, "external-link-filled", label, ActionKind::Flat, external).clicked() {
                let url = external_address(&self.web.location, home, env.session);
                super::context::request(ui.ctx(), super::context::CtxAction::OpenUrlExternal(url));
            }
        });
        if env.anonymous {
            ui.label(RichText::new(aurora_i18n::tr!("search-web-anonymous")).size(11.5).color(p.muted));
        }
        ui.add_space(4.0);
        let size = Vec2::new(ui.available_width(), (ui.available_height() - 2.0).max(120.0));
        // the links its page opens in a new window leave without the session
        self.web.redact_session(env.session);
        self.web.show(ui, p, env.paths, env.browser, env.cookie, size);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_web_tab_never_shows_or_hands_over_the_session() {
        let session = Uuid::from_u128(0x5E55_1011_0000_4000_8000_0000_0000_00A1);
        let access = aurora_net::search::AgentAccess::default();
        let home = crate::world::search::web_url("secondlife.com", "", access, "fr", Some(session));
        assert!(home.contains(&session.to_string()), "the page itself is loaded with it");
        let anonymous = crate::world::search::web_url("secondlife.com", "", access, "fr", None);
        // the field, before and after the first page reported its address
        assert_eq!(shown_address(&home, Some(session)), anonymous);
        assert_eq!(shown_address("", Some(session)), "");
        // the system browser gets the anonymous address
        assert_eq!(external_address("", &home, Some(session)), anonymous);
        assert_eq!(external_address(&home, &home, Some(session)), anonymous);
        let page = format!("https://search.secondlife.com/viewer/p?x=1&sid={session}");
        let external = external_address(&page, &home, Some(session));
        assert_eq!(external, "https://search.secondlife.com/viewer/p?x=1");
        assert!(!external.contains(&session.to_string()));
    }

    #[test]
    fn event_details_use_the_listed_start_until_a_precise_time_is_available() {
        let listed = Value::Dated {
            text: "11/04 14:00".into(),
            unix: 1_793_808_000,
        };
        assert_eq!(event_start(1_793_815_200, Some(&listed)), Some(1_793_815_200));
        assert_eq!(event_start(0, Some(&listed)), Some(1_793_808_000));
        let missing = Value::Dated {
            text: "TBD".into(),
            unix: 0,
        };
        assert_eq!(event_start(0, Some(&missing)), None);
        assert_eq!(event_start(0, None), None);
    }

    #[test]
    fn directory_day_steps_across_short_and_long_pacific_days() {
        // Saturday March 7 at 23:30 PST and Sunday November 1 at 00:30 PDT.
        let utc = |y, m, d, hour: i64, minute: i64| aurora_net::profile::days_from_civil(y, m, d) * 86_400 + hour * 3600 + minute * 60;
        assert_eq!(directory_day(utc(2026, 3, 8, 7, 30), 1), (3, 8, 0));
        assert_eq!(directory_day(utc(2026, 11, 1, 7, 30), 1), (11, 2, 1));
        assert_eq!(directory_day(utc(2026, 3, 9, 7, 30), -1), (3, 8, 0));
    }

    /// The details' hours from start to end (#1754 follow-up: a range, not
    /// "· 1:00", read as a zone's offset).
    #[test]
    fn event_hours_from_start_to_end() {
        // 2026-11-04 16:00 UTC, an hour: in GMT, in SLT (08:00 PST)
        let start = 1_793_808_000;
        assert_eq!(event_hours_at(start, 60, |_| 0), "16:00–17:00");
        assert_eq!(event_hours_at(start, 60, |_| -8 * 3600), "08:00–09:00");
        assert_eq!(event_hours_at(start, 90, |_| 3600), "17:00–18:30");
        // no duration: the start alone
        assert_eq!(event_hours_at(start, 0, |_| 0), "16:00");
        // past midnight, and over two days
        assert_eq!(event_hours_at(start, 9 * 60, |_| 0), "16:00–01:00 (+1)");
        assert_eq!(event_hours_at(start, 8 * 60, |_| 0), "16:00–00:00 (+1)");
        assert_eq!(event_hours_at(start, 50 * 60, |_| 0), "16:00–18:00 (+2)");
        // an end after the daylight saving switch of 2026-11-01 (09:00
        // UTC): 23:00 PDT to 01:00 PST is three real hours
        let before = 1_793_520_000 - 2 * 3600; // 2026-11-01 06:00 UTC, 23:00 PDT on 10/31
        assert_eq!(event_hours(before, 180, ClockZone::Slt), "23:00–01:00 (+1)");
        // the clock's zone
        assert_eq!(event_hours(start, 60, ClockZone::Slt), "08:00–09:00");
    }
}
