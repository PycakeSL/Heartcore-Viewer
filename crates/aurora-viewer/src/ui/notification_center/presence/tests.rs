use super::*;
use crate::ui::bars::{self, BellState, IslandsLook, StatusInfo};
use crate::ui::icons::Icons;
use crate::ui::notifications::{NotifUi, ToastEnv};
use crate::world::notifications::Notifications;
use egui::{Id, LayerId, Pos2};
use uuid::Uuid;

/// Two rectangles share some area (a common edge is not crossing).
fn overlaps(a: Rect, b: Rect) -> bool {
    a.intersect(b).is_positive()
}

/// The Legacy Viewer's ToastGap default, which the stacks start with.
const GAP: f32 = crate::ui::notifications::TOAST_GAP;

const ROOM: Rect = Rect::from_min_max(Pos2::new(8.0, 56.0), Pos2::new(1272.0, 680.0));

fn sizes(n: usize) -> Vec<Vec2> {
    (0..n).map(|i| Vec2::new(200.0 + 10.0 * i as f32, 44.0)).collect()
}

/// The oldest toast stands at the top right of the room and the next ones
/// below.
#[test]
fn toasts_start_from_the_top_right_and_stack_downwards() {
    let s = sizes(3);
    let rects: Vec<Rect> = stack(ROOM, &s, &[]).into_iter().map(|r| r.expect("fits")).collect();
    for (r, size) in rects.iter().zip(&s) {
        assert_eq!(r.size(), *size);
        assert!(ROOM.contains_rect(*r), "{r:?}");
        assert_eq!(r.right(), ROOM.right());
    }
    assert_eq!(rects[0].top(), ROOM.top());
    assert_eq!(rects[1].top(), rects[0].bottom() + GAP);
    assert_eq!(rects[2].top(), rects[1].bottom() + GAP);
}

/// Chat lines across the column shorten the room from below; beside it
/// they change nothing.
#[test]
fn the_chat_lines_shorten_the_room_from_below() {
    let low = Rect::from_min_max(ROOM.min, Pos2::new(ROOM.right(), 180.0));
    let s = sizes(2);
    let across = Rect::from_min_max(Pos2::new(900.0, 140.0), Pos2::new(1272.0, 174.0));
    let rects = stack(low, &s, &[across]);
    assert!(rects[0].is_none(), "only the newest fits above the lines");
    assert!(!overlaps(rects[1].expect("fits"), across));
    let beside = Rect::from_min_max(Pos2::new(8.0, 140.0), Pos2::new(560.0, 174.0));
    assert!(stack(low, &s, &[beside]).iter().all(Option::is_some));
}

/// A room lower than the stack keeps the newest toasts that fit, never
/// past its edges; one lower than a toast shows none.
#[test]
fn a_low_room_keeps_the_newest_that_fit() {
    let low = Rect::from_min_max(Pos2::new(8.0, 56.0), Pos2::new(1272.0, 160.0));
    let rects = stack(low, &sizes(4), &[]);
    assert_eq!(rects.iter().map(Option::is_some).collect::<Vec<_>>(), [false, false, true, true]);
    assert!(rects.iter().flatten().all(|r| low.contains_rect(*r)));
    let tiny = Rect::from_min_max(Pos2::new(8.0, 56.0), Pos2::new(1272.0, 90.0));
    assert!(stack(tiny, &sizes(2), &[]).iter().all(Option::is_none));
}

/// While busy a new toast waits; it shows when the place is free if it
/// arrived less than `PRESENCE` before, else it is dropped; a shown one
/// leaves when the place gets busy.
#[test]
fn a_toast_waits_for_the_place_then_shows_or_is_dropped() {
    let toast = |id, arrived| Toast { id, arrived, shown: None };
    let mut t = vec![toast(1, 0.0), toast(2, 0.0)];
    advance(&mut t, 0.0, true);
    assert!(t.iter().all(|t| t.shown.is_none()));
    advance(&mut t, PRESENCE - 0.5, true);
    assert_eq!(t.len(), 2, "still waiting");
    let free = PRESENCE - 0.4;
    advance(&mut t, free, false);
    assert!(t.iter().all(|t| t.shown == Some(free)), "shown once free");
    // a whole PRESENCE from the moment it shows, then the fade
    advance(&mut t, free + PRESENCE, false);
    assert_eq!(t.len(), 2);
    advance(&mut t, free + PRESENCE + PRESENCE_FADE + 0.01, false);
    assert!(t.is_empty());
    // waited too long: dropped without ever showing
    let mut t = vec![toast(3, 10.0)];
    advance(&mut t, 10.0 + PRESENCE, true);
    assert!(t.is_empty());
    // shown, then a card unrolls over its place: it leaves
    let mut t = vec![toast(4, 20.0)];
    advance(&mut t, 20.0, false);
    advance(&mut t, 21.0, true);
    assert!(t.is_empty());
}

/// The top bar's state the geometry test draws the bars with.
fn status() -> StatusInfo<'static> {
    StatusInfo {
        location_hidden: false,
        show_huds: true,
        hud_keys: String::new(),
        hud_zoom: 1.0,
        region: "Aurora Demo",
        parcel: "Aurora Plaza",
        tp_back: None,
        tp_forward: None,
        tp_session: Default::default(),
        landmarks: Default::default(),
        maturity: "",
        position: glam::Vec3::new(132.0, 126.0, 33.0),
        fps: 60.0,
        fg_rates: None,
        flying: false,
        seated: false,
        ping_ms: 38,
        balance: Some(1000),
        show_balance: true,
        balance_gains: Vec::new(),
        balance_ink: crate::theme::Theme::default().palette().ink,
        balance_rows: crate::ui::balance_gains::Shown::BOTH,
        slurl: String::new(),
        status: Default::default(),
        ban_lines: 0,
        parcel_icons: Vec::new(),
        local_env: false,
        env_keys: Default::default(),
        toggles: Default::default(),
        double_click: Default::default(),
        quickjump: false,
        friends_only: false,
        show_name_tags: true,
        fly_override: false,
        quiet_snapshots: false,
        animation_speed: 1.0,
        slow_motion_animations: false,
        release_keys: false,
        marketplace: false,
        avatar_welcome: false,
        destinations: false,
        parcel_landmark: None,
        can_set_home: false,
        can_go_home: true,
        home_entry: true,
        release_notes: false,
        region_console: false,
        islands: IslandsLook { stretch: true },
        own_name: "Aurora Demo",
        own_pic: None,
        recent: Vec::new(),
        favorites: Box::leak(Box::default()),
        system_island: Default::default(),
        net_in: 0.0,
        net_loss: 0.0,
        graphics_preset: None,
        graphics_saved: Vec::new(),
        fps_cap: true,
        fps_limit: 120,
        fps_target: Some(120.0),
        camera_preset: Default::default(),
        interface_hidden: false,
        interface_keys: String::new(),
        edit_particles: false,
        save_to_contents: false,
        build_options: Default::default(),
        health: Default::default(),
        world_overlays: Default::default(),
        show_transparency: false,
        hidden_types: Default::default(),
        render_type_keys: Default::default(),
        ui_feature_keys: Default::default(),
    }
}

/// What a frame of the viewer drew where the friends' toasts must not go.
struct Frame {
    /// The islands of the top bar, then the chat's and the dock.
    bars: Vec<Rect>,
    chat: Option<Rect>,
    toasts: Option<Rect>,
    /// The center's panel (its list or its cards).
    panel: Option<Rect>,
}

/// What the center shows besides the friends' toasts.
#[derive(Clone, Copy, PartialEq)]
enum Center {
    Nothing,
    /// A card rolled out under the bell.
    Card,
    /// The bell's list open.
    List,
}

/// A few frames of the viewer's chrome as `App` draws it (the bars, the
/// room they leave, the nearby chat lines, the center) with three friends'
/// toasts, in a window `size` large.
fn frames(size: Vec2) -> Frame {
    frames_with(size, Center::Nothing)
}

fn frames_with(size: Vec2, center: Center) -> Frame {
    let ctx = egui::Context::default();
    let p = crate::theme::Theme::default().palette();
    let icons = Icons::default();
    let skin = crate::ui::skin::Layout::default();
    let settings = crate::settings::Settings::default();
    let mut panels = crate::ui::Panels::from_settings(&settings);
    let mut audio = settings.audio.clone();
    let mut audio_ui = crate::ui::audio::AudioUi::default();
    let mut toolbar = crate::ui::toolbar::ToolbarUi::default();
    let toolbar_settings = crate::ui::toolbar::ToolbarSettings::default();
    let mut chat_ui = crate::ui::chat::ChatUi::default();
    let gestures = crate::gestures::Manager::default();
    let mut notif = NotifUi::default();
    let mut list = Notifications::default();
    let mut history = crate::world::notification_history::History::default();
    let mut emoji = crate::ui::emoji::Emoji::load();
    let pics = std::collections::HashMap::new();
    let mut world = crate::world::World::new(std::sync::Arc::new(crate::scene::avatar::AvatarLibrary::load()));
    // six chat lines, some of them wrapping: the most the chat shows
    for i in 0..6 {
        world.system_message(format!(
            "Line {i} of the nearby chat, long enough to fill the width of the chat lines and wrap onto a second row of text"
        ));
    }
    let st = status();
    if center == Center::Card {
        list.push(
            crate::world::notifications::Kind::Info,
            "Lune paid you L$50",
            "",
            crate::world::notifications::Data::None,
        );
    }
    notif.open = center == Center::List;
    for i in 0..3u128 {
        list.push_presence(Uuid::from_u128(100 + i), format!("Friend {i} is online."), true);
    }
    for frame in 0..8 {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            time: Some(0.1 * f64::from(frame)),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            let (_, _, bottom_top, _) = bars::bottom_bar(
                ui,
                &p,
                &icons,
                &skin,
                &mut toolbar,
                &toolbar_settings,
                &mut panels,
                &mut chat_ui,
                &gestures,
                0,
                None,
                false,
                false,
                false,
                &mut 0.0,
                &mut bars::MicButton::default(),
                false,
                Some(&mut emoji),
            );
            bars::top::show(
                ui,
                &p,
                &icons,
                &mut panels,
                &st,
                &mut audio,
                &mut audio_ui,
                Default::default(),
                &mut notif,
                BellState::default(),
                &mut toolbar,
                &toolbar_settings,
            );
            // the room the bars leave, as App reports it
            let area = crate::ui::layout::bars_room(ui.available_rect_before_wrap(), bottom_top);
            crate::ui::layout::set_work_area(ui.ctx(), area);
            let (mut names, mut wanted) = Default::default();
            crate::ui::chat::toasts(
                ui.ctx(),
                &p,
                &mut emoji,
                &world,
                &pics,
                &mut names,
                &mut wanted,
                crate::ui::chat::LinesPlace::above(bottom_top),
                20.0,
                40,
            );
            let mut env = ToastEnv {
                pics: &pics,
                images: &std::collections::HashMap::new(),
                emoji: &mut emoji,
                hidden: false,
                scripts_in_view: false,
                message_seconds: 30.0,
                restart: None,
            };
            crate::ui::notification_center::show(ui.ctx(), &p, &icons, &world, &mut list, &mut history, &mut notif, &mut env, false);
        });
        out.textures_delta.clear();
    }
    let visible = |layer: LayerId| ctx.memory(|m| m.areas().visible_last_frame(&layer).then(|| m.area_rect(layer.id)).flatten());
    let bars = ["menu", "place", "status", "media", "bell", "chat", "dock"]
        .into_iter()
        .filter_map(|name| visible(LayerId::new(egui::Order::Middle, Id::unique(("bars_island", name)))))
        .collect();
    Frame {
        bars,
        chat: visible(LayerId::new(egui::Order::Background, Id::unique("chat_toasts"))),
        toasts: visible(LayerId::new(egui::Order::Foreground, Id::unique("notification_presence"))),
        panel: visible(LayerId::new(egui::Order::Foreground, Id::unique("notification_center"))),
    }
}

/// At the three widths of the mockup (and in a very low window), the friends'
/// toasts stay on the screen and cross neither a bar nor the nearby chat
/// lines.
#[test]
fn the_toasts_never_cross_a_bar_nor_the_chat_lines() {
    let windows = [
        Vec2::new(1280.0, 720.0),
        Vec2::new(1536.0, 864.0),
        Vec2::new(1920.0, 1080.0),
        // the lowest window the viewer opens, and lower still
        Vec2::new(1280.0, 560.0),
        Vec2::new(1280.0, 300.0),
    ];
    for size in windows {
        let case = format!("{size:?}");
        let f = frames(size);
        // the bars were drawn
        assert_eq!(f.bars.len(), 7, "{case}: bars {:?}", f.bars);
        let chat = f.chat.unwrap_or_else(|| panic!("{case}: no chat lines"));
        let low = size.y < 400.0;
        let Some(toasts) = f.toasts else {
            assert!(low, "{case}: no toast shown");
            continue;
        };
        // three toasts of ~44 px and their gaps
        assert!(size.y < 700.0 || toasts.height() > 3.0 * 40.0, "{case}: {toasts:?}");
        assert!(Rect::from_min_size(Pos2::ZERO, size).contains_rect(toasts), "{case}: {toasts:?}");
        for bar in &f.bars {
            assert!(!overlaps(toasts, *bar), "{case}: {toasts:?} over the bar {bar:?}");
        }
        assert!(!overlaps(toasts, chat), "{case}: {toasts:?} over the chat lines {chat:?}");
    }
}

/// Frames of Aurora's center alone over a 1280 × 720 room, to click on the
/// friends' toasts.
struct Clicks {
    ctx: egui::Context,
    list: Notifications,
    notif: NotifUi,
    history: crate::world::notification_history::History,
    emoji: crate::ui::emoji::Emoji,
    world: crate::world::World,
    time: f64,
    /// The bell the bars report each frame (None: not drawn yet).
    bell: Option<Rect>,
    /// The view kept clear but for the script floaters (mouselook).
    mouselook: bool,
}

impl Clicks {
    fn new() -> Self {
        Self {
            ctx: egui::Context::default(),
            list: Notifications::default(),
            notif: NotifUi::default(),
            history: Default::default(),
            emoji: crate::ui::emoji::Emoji::load(),
            world: crate::world::World::new(std::sync::Arc::new(crate::scene::avatar::AvatarLibrary::load())),
            time: 0.0,
            bell: Some(Rect::from_min_size(Pos2::new(1236.0, 8.0), Vec2::splat(36.0))),
            mouselook: false,
        }
    }

    /// One frame with `events`; the answers of the center.
    fn frame(&mut self, events: Vec<egui::Event>) -> Vec<(u64, crate::world::notifications::Response)> {
        let p = crate::theme::Theme::default().palette();
        let icons = Icons::default();
        let pics = std::collections::HashMap::new();
        self.time += 0.1;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let mut answers = Vec::new();
        let mut out = self.ctx.run_ui(input, |ui| {
            crate::ui::layout::set_work_area(ui.ctx(), Rect::from_min_max(Pos2::new(8.0, 52.0), Pos2::new(1272.0, 664.0)));
            // the bell island at the top right, as the bars report it
            self.notif.bell = self.bell;
            let mut env = ToastEnv {
                pics: &pics,
                images: &std::collections::HashMap::new(),
                emoji: &mut self.emoji,
                hidden: self.mouselook,
                scripts_in_view: self.mouselook,
                message_seconds: 30.0,
                restart: None,
            };
            answers = crate::ui::notification_center::show(
                ui.ctx(),
                &p,
                &icons,
                &self.world,
                &mut self.list,
                &mut self.history,
                &mut self.notif,
                &mut env,
                false,
            )
            .0;
        });
        out.textures_delta.clear();
        answers
    }

    /// The friends' toasts' area, after a few frames to lay them out.
    fn toasts(&mut self) -> Option<Rect> {
        for _ in 0..3 {
            self.frame(Vec::new());
        }
        let layer = LayerId::new(egui::Order::Foreground, Id::unique("notification_presence"));
        self.ctx
            .memory(|m| m.areas().visible_last_frame(&layer).then(|| m.area_rect(layer.id)).flatten())
    }

    /// A click at `pos`: what the center answered.
    fn click(&mut self, pos: Pos2) -> Vec<(u64, crate::world::notifications::Response)> {
        let button = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let mut answers = self.frame(vec![egui::Event::PointerMoved(pos), button(true)]);
        answers.extend(self.frame(vec![button(false)]));
        answers
    }
}

/// The center answered only `Response::Open` for `id`: the IM opens.
fn opens_im(answers: &[(u64, crate::world::notifications::Response)], id: u64) -> bool {
    matches!(answers, [(i, crate::world::notifications::Response::Open)] if *i == id)
}

/// A click on a friend's "online" toast opens an IM with them
/// (`Response::Open`); an "offline" toast is not clickable. A toast that waited under the open list
/// keeps that click once it shows.
#[test]
fn a_click_on_an_online_toast_opens_an_im() {
    let mut c = Clicks::new();
    let id = c.list.push_presence(Uuid::from_u128(2), "Orion is online.", true);
    let rect = c.toasts().expect("a toast");
    assert!(opens_im(&c.click(rect.center()), id));

    let mut c = Clicks::new();
    c.list.push_presence(Uuid::from_u128(3), "Lune is offline.", false);
    let rect = c.toasts().expect("a toast");
    assert!(c.click(rect.center()).is_empty(), "an offline toast is not clickable");
    // waiting under the bell's open list, then shown when it closes
    let mut c = Clicks::new();
    c.notif.open = true;
    let id = c.list.push_presence(Uuid::from_u128(2), "Orion is online.", true);
    assert!(c.toasts().is_none(), "waits while the list is open");
    c.notif.open = false;
    let rect = c.toasts().expect("shown once the list is closed");
    assert!(opens_im(&c.click(rect.center()), id));
}

/// The center's open list, its cards and the friends' toasts
/// are as wide as the center and end under the bell, inside the end
/// of the top bar, at the three widths of the mockup.
#[test]
fn the_center_ends_with_the_top_bar() {
    let close = |a: f32, b: f32| (a - b).abs() <= 0.5;
    let width = crate::ui::notification_center::WIDTH;
    for size in [Vec2::new(1280.0, 720.0), Vec2::new(1536.0, 864.0), Vec2::new(1920.0, 1080.0)] {
        let checked = |f: &Frame, shown: Option<Rect>| {
            let shown = shown.unwrap_or_else(|| panic!("{size:?}: nothing shown"));
            // (the bell's island, which ends the bar)
            let bar = f.bars[4];
            assert!(close(shown.width(), width), "{size:?}: {shown:?}");
            let inside = bar.right() - shown.right();
            assert!((-0.5..=8.0).contains(&inside), "{size:?}: {shown:?}, bar {bar:?}");
        };
        for center in [Center::List, Center::Card] {
            let f = frames_with(size, center);
            checked(&f, f.panel);
        }
        let f = frames(size);
        checked(&f, f.toasts);
    }
}

/// #4363: a session that starts in mouselook has no bell drawn (the bars
/// are hidden): a script menu's card still unrolls, at the top right.
#[test]
fn a_script_menu_unrolls_in_mouselook_before_any_bell() {
    let mut f = Clicks::new();
    f.bell = None;
    f.mouselook = true;
    let menu = f.list.push(
        crate::world::notifications::Kind::Script,
        "Fountain",
        "Pick a colour",
        crate::world::notifications::Data::Dialog {
            sender: ([127, 0, 0, 1], 13000).into(),
            object: Uuid::from_u128(9),
            object_name: "Fountain".into(),
            own_object: false,
            channel: -5,
            buttons: vec!["Violet".into()],
        },
    );
    for _ in 0..30 {
        f.frame(Vec::new());
    }
    assert_eq!(f.notif.center.peek.iter().map(|p| p.id).collect::<Vec<_>>(), vec![menu]);
    let panel = f.notif.center.panel.expect("the card is drawn");
    assert!(panel.right() <= 1280.0 && panel.top() < 80.0, "{panel:?}");
    assert!(panel.right() > 1000.0, "at the top right: {panel:?}");
}
