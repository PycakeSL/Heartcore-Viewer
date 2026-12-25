// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llpreviewtexture.cpp, newview/llpreviewtexture.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

use super::*;
use crate::world::inventory::{FetchState, Folder, Inventory};
use aurora_net::inventory::InvFolder;

fn folder(inv: &mut Inventory, id: u128, parent: Uuid, kind: i32, name: &str) -> Uuid {
    let id = Uuid::from_u128(id);
    inv.folders.insert(
        id,
        Folder {
            info: InvFolder {
                id,
                parent,
                type_default: kind,
                name: name.into(),
                ..Default::default()
            },
            children: Vec::new(),
            items: Vec::new(),
            state: FetchState::Fetched,
            library: false,
        },
    );
    if let Some(parent) = inv.folders.get_mut(&parent) {
        parent.children.push(id);
    }
    id
}
fn inventory() -> (Inventory, Uuid, Uuid) {
    let mut inv = Inventory::default();
    let root = folder(&mut inv, 1, Uuid::nil(), 8, "Inventory");
    inv.root = root;
    folder(&mut inv, 2, root, 14, "Trash");
    let resources = folder(&mut inv, 4, root, -1, "Resources");
    let source = folder(&mut inv, 5, root, -1, "Stone");
    (inv, resources, source)
}

#[test]
fn texture_library_material_preview_keeps_orbit_and_drag_handle_independent() {
    use aurora_net::inventory::InvItem;
    use std::sync::Arc;
    let _inline = crate::scene::jobs::execute_inline_on_this_thread();
    let avatars = Arc::new(crate::scene::avatar::AvatarLibrary::load());
    for size in [Vec2::new(1280.0, 800.0), Vec2::new(800.0, 560.0)] {
        let (mut inv, library, _) = inventory();
        let item = Uuid::from_u128(82);
        let asset = Uuid::from_u128(83);
        inv.add_items(vec![InvItem {
            id: item,
            parent: library,
            asset_id: asset,
            asset_type: 57,
            name: "Material".into(),
            ..Default::default()
        }]);
        let mut world = World::new(avatars.clone());
        world.agent_id = Uuid::from_u128(70);
        world.inventory = inv;
        let mut scene = Scene::new(std::env::temp_dir(), avatars.clone());
        scene.materials.insert(asset, aurora_assets::PbrMaterial::default());
        let ctx = egui::Context::default();
        let mut library = LibraryUi {
            agent: world.agent_id,
            ..Default::default()
        };
        library.open_preview(&ctx, &world, item);
        let mut preferences = Preferences::default();
        let mut time = 0.0;
        let mut frame = |events: Vec<egui::Event>, library: &mut LibraryUi| {
            time += 1.0 / 60.0;
            let mut actions = Vec::new();
            let mut dropped = None;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |host| {
                    actions = library.show(
                        host.ctx(),
                        &crate::theme::Theme::default().palette(),
                        &mut world,
                        &mut scene,
                        &HashMap::new(),
                        &mut preferences,
                    );
                    if let Some(drag) = super::super::inventory::world_drag(host.ctx())
                        && drag.released
                    {
                        dropped = Some(drag.item);
                        egui::DragAndDrop::clear_payload(host.ctx());
                    }
                },
            );
            output.textures_delta.clear();
            assert!(actions.is_empty(), "preview gestures must not apply to the edit selection");
            dropped
        };
        // the preview job runs on this thread: its model is there after a
        // few frames, whatever the load of the machine
        let ready = (0..10).any(|_| {
            frame(Vec::new(), &mut library);
            ctx.data(|d| d.get_temp::<egui::Rect>(egui::Id::unique(("resource_material_scene", item))))
                .is_some()
        });
        assert!(ready, "material preview not shown");
        for _ in 0..8 {
            frame(Vec::new(), &mut library);
        }
        let rect = |key| {
            ctx.data(|d| d.get_temp::<egui::Rect>(egui::Id::unique((key, item))))
                .expect("preview control")
        };
        let image = rect("resource_material_scene");
        let handle = rect("resource_material_handle");
        let window = ctx
            .memory(|m| m.area_rect(egui::Id::unique(preview_window_id(item))))
            .expect("preview floater");
        assert!(window.contains_rect(handle), "the handle must fit the compact preview");
        assert!(!image.intersects(handle), "the orbit surface and handle must not overlap");
        let button = |pos, pressed| {
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    pressed,
                    button: egui::PointerButton::Primary,
                    modifiers: Default::default(),
                },
            ]
        };
        let before = library.windows[0].view;
        let orbit = image.center() + egui::vec2(40.0, 15.0);
        frame(button(image.center(), true), &mut library);
        frame(vec![egui::Event::PointerMoved(orbit)], &mut library);
        assert_ne!(library.windows[0].view.yaw, before.yaw);
        assert_ne!(library.windows[0].view.pitch, before.pitch);
        assert!(
            egui::DragAndDrop::payload::<InvDrag>(&ctx).is_none(),
            "orbiting must never create inventory cargo"
        );
        frame(button(orbit, false), &mut library);
        let camera = library.windows[0].view;
        frame(button(handle.center(), true), &mut library);
        frame(button(handle.center(), false), &mut library);
        assert!(
            egui::DragAndDrop::payload::<InvDrag>(&ctx).is_none(),
            "a plain click on the handle has no side effect"
        );
        frame(button(handle.center(), true), &mut library);
        frame(
            vec![egui::Event::PointerMoved(handle.center() + egui::vec2(18.0, 0.0))],
            &mut library,
        );
        assert_eq!(egui::DragAndDrop::payload::<InvDrag>(&ctx).expect("material cargo").0, item);
        assert!(
            library.windows[0].view == camera,
            "dragging the handle must not change the preview camera"
        );
        let target = egui::pos2(50.0, size.y - 35.0);
        frame(vec![egui::Event::PointerMoved(target)], &mut library);
        assert_eq!(frame(button(target, false), &mut library), Some(item));
        assert!(library.windows[0].view == camera);
    }
}

#[test]
fn resource_previews_coexist_keep_their_cameras_and_close_independently() {
    use aurora_net::inventory::InvItem;
    use std::sync::Arc;
    let _inline = crate::scene::jobs::execute_inline_on_this_thread();
    let avatars = Arc::new(crate::scene::avatar::AvatarLibrary::load());
    let (mut inv, library_folder, outside) = inventory();
    let items = [91, 92, 93, 94].map(Uuid::from_u128);
    let texture = Uuid::from_u128(95);
    let material = Uuid::from_u128(96);
    for (index, id) in items.into_iter().enumerate() {
        inv.add_items(vec![InvItem {
            id,
            parent: if index % 2 == 0 { library_folder } else { outside },
            asset_id: if index < 2 { texture } else { material },
            asset_type: if index < 2 { 0 } else { 57 },
            name: format!("Preview {index}"),
            ..Default::default()
        }]);
    }
    let link = Uuid::from_u128(97);
    inv.add_items(vec![InvItem {
        id: link,
        asset_id: items[2],
        asset_type: 24,
        ..Default::default()
    }]);
    let mut world = World::new(avatars.clone());
    world.agent_id = Uuid::from_u128(70);
    world.inventory = inv;
    let mut scene = Scene::new(std::env::temp_dir(), avatars);
    scene.materials.insert(material, aurora_assets::PbrMaterial::default());
    let ctx = egui::Context::default();
    let image = ctx.load_texture(
        "concurrent preview",
        egui::ColorImage::filled([128, 64], egui::Color32::GRAY),
        Default::default(),
    );
    let images = HashMap::from([(texture, image)]);
    let mut resources = LibraryUi::default();
    for (index, item) in items.into_iter().enumerate() {
        widgets::place_floater(
            &ctx,
            &preview_window_id(item),
            egui::pos2(20.0 + (index % 2) as f32 * 340.0, 60.0 + (index / 2) as f32 * 360.0),
            Vec2::new(280.0, 300.0),
        );
        resources.open_preview(&ctx, &world, item);
    }
    let mut preferences = Preferences::default();
    let mut time = 0.0;
    let mut frame = |events: Vec<egui::Event>, resources: &mut LibraryUi, world: &mut World| {
        time += 1.0 / 60.0;
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1280.0, 1000.0))),
                time: Some(time),
                events,
                ..Default::default()
            },
            |host| {
                assert!(
                    resources
                        .show(
                            host.ctx(),
                            &crate::theme::Theme::default().palette(),
                            world,
                            &mut scene,
                            &images,
                            &mut preferences,
                        )
                        .is_empty()
                );
            },
        );
        output.textures_delta.clear();
    };
    // the preview jobs run on this thread (see the test above)
    let ready = (0..10).any(|_| {
        frame(Vec::new(), &mut resources, &mut world);
        items[2..].iter().all(|item| {
            ctx.data(|d| d.get_temp::<egui::Rect>(egui::Id::unique(("resource_material_scene", *item))))
                .is_some()
        })
    });
    assert!(ready, "material previews not shown");
    for _ in 0..8 {
        frame(Vec::new(), &mut resources, &mut world);
    }
    assert_eq!(resources.windows.len(), 4);
    for item in items {
        let window = ctx
            .memory(|m| m.area_rect(egui::Id::unique(preview_window_id(item))))
            .expect("independent preview");
        let key = if item == items[0] || item == items[1] {
            "resource_texture_preview"
        } else {
            "resource_material_scene"
        };
        let content = ctx
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::unique((key, item))))
            .expect("visible preview content");
        assert!(window.contains_rect(content), "{window:?} {content:?}");
    }
    let button = |pos, pressed| {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                pressed,
                button: egui::PointerButton::Primary,
                modifiers: Default::default(),
            },
        ]
    };
    let canvas = ctx
        .data(|d| d.get_temp::<egui::Rect>(egui::Id::unique(("resource_material_scene", items[2]))))
        .expect("material scene");
    let initial = resources.windows[2].view;
    let other = resources.windows[3].view;
    frame(button(canvas.center(), true), &mut resources, &mut world);
    let orbit = canvas.center() + egui::vec2(40.0, 15.0);
    frame(vec![egui::Event::PointerMoved(orbit)], &mut resources, &mut world);
    frame(button(orbit, false), &mut resources, &mut world);
    let camera = resources.windows[2].view;
    assert!(camera != initial);
    assert!(
        resources.windows[3].view == other,
        "a second instance of the same asset keeps its camera"
    );
    resources.open_preview(&ctx, &world, link);
    frame(Vec::new(), &mut resources, &mut world);
    assert_eq!(resources.windows.len(), 4, "a link focuses the same item window");
    assert!(resources.windows[2].view == camera, "reopening preserves the camera");
    let id = preview_window_id(items[2]);
    let window = ctx.memory(|m| m.area_rect(egui::Id::unique(&id))).expect("preview");
    let minimize = egui::pos2(window.right() - 40.0, window.top() + 19.0);
    frame(button(minimize, true), &mut resources, &mut world);
    frame(button(minimize, false), &mut resources, &mut world);
    frame(Vec::new(), &mut resources, &mut world);
    assert!(widgets::floater_minimized(&ctx, &id));
    resources.open_preview(&ctx, &world, items[2]);
    for _ in 0..8 {
        frame(Vec::new(), &mut resources, &mut world);
    }
    assert!(!widgets::floater_minimized(&ctx, &id));
    assert!(resources.windows[2].view == camera);
    let last = ctx
        .memory(|m| m.area_rect(egui::Id::unique(preview_window_id(items[3]))))
        .expect("last preview");
    let close = egui::pos2(last.right() - 18.0, last.top() + 19.0);
    frame(button(close, true), &mut resources, &mut world);
    frame(button(close, false), &mut resources, &mut world);
    frame(Vec::new(), &mut resources, &mut world);
    assert_eq!(resources.windows.iter().map(|w| w.id).collect::<Vec<_>>(), items[..3]);
    assert!(resources.windows[2].view == camera);
    // Moving an item out of the library does not replace or close its preview.
    world.inventory.items.get_mut(&items[2]).expect("material").parent = outside;
    frame(Vec::new(), &mut resources, &mut world);
    assert_eq!(resources.windows.len(), 3);
}

/// The 360° view of a texture opens a window on the image, never a way out:
/// Copy UUID and Save As keep the gates of the flat preview, for the owner's
/// item, a group-owned one, someone else's, a Library item, and each missing
/// right (LLPreviewTexture::postBuild, canSaveAs).
#[test]
fn the_gates_need_full_permissions() {
    use crate::world::inventory::actions::{COPY, FULL, MODIFY, TRANSFER};
    let agent = Uuid::from_u128(77);
    let other = Uuid::from_u128(78);
    let mut inv = Inventory {
        owner: agent,
        ..Default::default()
    };
    let item = |owner: Uuid, group_owned: bool, owner_mask: u32, everyone_mask: u32| aurora_net::inventory::InvItem {
        owner,
        group_owned,
        owner_mask,
        everyone_mask,
        ..Default::default()
    };
    let cases = [
        ("the owner's, full", item(agent, false, 0x7fffffff, 0), true),
        ("group-owned", item(agent, true, 0x7fffffff, 0), false),
        ("someone else's", item(other, false, 0x7fffffff, 0), false),
        ("a Library item, copy only", item(other, false, 0, COPY), false),
        ("a Library item, everyone full", item(other, false, 0, FULL), true),
        ("no copy", item(agent, false, MODIFY | TRANSFER, 0), false),
        ("no transfer", item(agent, false, COPY | MODIFY, 0), false),
        ("no modify", item(agent, false, COPY | TRANSFER, 0), false),
    ];
    assert_eq!(cases.len(), 8);
    for (name, it, allowed) in cases {
        let it = aurora_net::inventory::InvItem {
            id: Uuid::from_u128(1),
            asset_id: Uuid::from_u128(2),
            ..it
        };
        inv.items.insert(it.id, it.clone());
        let shown = rules::asset_uuid_shown_to(&inv, it.asset_id, false);
        let gates = texture_view::gates(rules::held(&inv, &it), shown);
        assert_eq!((gates.copy_uuid, gates.save_as), (allowed, allowed), "{name}");
    }
}

/// An Aurora 360° upload opens as a panorama; any other 2:1 texture offers
/// the switch, off; the user's choice wins; nothing else is eligible.
#[test]
fn only_wide_two_to_one_textures_offer_the_panorama_and_the_marker_turns_it_on() {
    use super::windows::panorama_state;
    assert_eq!(panorama_state(Some((2048, 1024)), "360 Snapshot : Aurora", None), (true, true));
    assert_eq!(panorama_state(Some((2048, 1024)), "Wide sky", None), (true, false));
    assert_eq!(panorama_state(Some((2048, 1024)), "Wide sky", Some(true)), (true, true));
    assert_eq!(
        panorama_state(Some((2048, 1024)), "360 Snapshot : Aurora", Some(false)),
        (true, false)
    );
    assert_eq!(panorama_state(Some((1024, 1024)), "360 Snapshot : Aurora", None), (false, false));
    assert_eq!(panorama_state(Some((128, 64)), "360 Snapshot : x", Some(true)), (false, false));
    assert_eq!(panorama_state(None, "360 Snapshot : x", None), (false, false), "size not known yet");
}

/// "Save as" of a batch (`begin_exports`) refuses what the preview's Save As
/// refuses: an item the agent may not copy, modify and transfer is never
/// exported, whatever the view it was looked at in.
#[test]
fn a_batch_export_refuses_what_lacks_full_permissions() {
    use crate::world::inventory::actions::{COPY, FULL, MODIFY, TRANSFER};
    let avatars = std::sync::Arc::new(crate::scene::avatar::AvatarLibrary::load());
    let mut world = World::new(avatars);
    world.agent_id = Uuid::from_u128(70);
    world.inventory.owner = world.agent_id;
    let masks = [
        ("full", FULL),
        ("no copy", MODIFY | TRANSFER),
        ("no transfer", COPY | MODIFY),
        ("no modify", COPY | TRANSFER),
    ];
    world.inventory.add_items(
        masks
            .iter()
            .enumerate()
            .map(|(n, (name, mask))| aurora_net::inventory::InvItem {
                id: Uuid::from_u128(800 + n as u128),
                asset_id: Uuid::from_u128(900 + n as u128),
                asset_type: 0,
                name: (*name).into(),
                owner: world.agent_id,
                owner_mask: *mask,
                ..Default::default()
            })
            .collect(),
    );
    let ctx = egui::Context::default();
    for (n, (name, mask)) in masks.iter().enumerate() {
        let mut ui = LibraryUi::default();
        ui.begin_exports(&ctx, &world, vec![Uuid::from_u128(800 + n as u128)], true);
        let opened = ui.windows.iter().any(|w| w.id == Uuid::from_u128(800 + n as u128));
        assert_eq!(opened, mask & FULL == FULL, "{name}: a single export opens its preview and starts");
        assert!(ui.export_folder.is_none() && ui.export_items.is_empty());
    }
    // all at once: only the full one is exported (alone, so through its preview)
    let mut ui = LibraryUi::default();
    ui.begin_exports(&ctx, &world, (800..804).map(Uuid::from_u128).collect(), true);
    assert_eq!(ui.windows.iter().map(|w| w.id).collect::<Vec<_>>(), vec![Uuid::from_u128(800)]);
}
