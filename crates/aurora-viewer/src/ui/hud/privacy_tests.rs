// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   llmessage/llavatarnamecache.cpp, llmessage/llavatarnamecache.h,
//   newview/llhudtext.cpp, newview/llhudtext.h, newview/llvoavatar.cpp,
//   newview/llvoavatar.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
//   newview/rlvactions.cpp, newview/rlvactions.h, newview/rlvcommon.cpp
//     Copyright (c) 2009-2020, Kitty Barnett
//     originally LGPL 2.1
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! RLVa privacy of the name tags and the floating texts, as the Legacy
//! Viewer's LLVOAvatar::idleUpdateNameTag and LLHUDText::setString.

use super::*;
use uuid::Uuid;

fn demo_world() -> World {
    let mut world = World::new(std::sync::Arc::new(crate::scene::avatar::AvatarLibrary::load()));
    for event in crate::demo::events().into_iter().chain(crate::demo::tags::events()) {
        world.apply(event);
    }
    world.rlva_configure(true);
    world
}

fn restrict(world: &mut World, command: &str) {
    world.rlva_console_input(command);
    world.refresh_rlva_privacy();
}

/// A world object (not an avatar, not worn) and its id, given `text`.
fn texted(world: &mut World, text: &str) -> Uuid {
    let (idx, id) = world
        .objects
        .iter()
        .find(|(idx, o)| !o.is_avatar() && o.parent_id == 0 && world.hud_root(*idx).is_none())
        .map(|(idx, o)| (idx, o.full_id))
        .expect("the demo has objects");
    world.objects.get_mut(idx).expect("object").text = text.to_owned();
    id
}

/// A resident around us, with the display name RlvUtil::filterNames looks
/// for: a cached one (LLAvatarNameCache::get), given here when the demo has
/// none yet.
fn near(world: &mut World) -> (Uuid, String) {
    let me = world.agent_id;
    let id = crate::world::radar::sightings(world)
        .into_iter()
        .map(|s| s.id)
        .find(|id| *id != me)
        .expect("the demo has residents around");
    if world.social.avatar_names.raw(&id).is_none() {
        world.social.avatar_names.on_legacy(id, "Near", "Tester");
    }
    let name = world.social.avatar_names.raw(&id).expect("cached").display_name.clone();
    (id, name)
}

/// RlvUtil::filterNames (rlvcommon.cpp) ends with filterMentions: in a
/// floating text a hidden resident's mention link becomes "@" and their
/// stand-in.
#[test]
fn a_floating_text_mention_of_a_hidden_resident_is_frozen() {
    let mut world = demo_world();
    let (resident, _) = near(&mut world);
    let text = format!("ask secondlife:///app/agent/{resident}/mention");
    let object = texted(&mut world, &text);
    assert_eq!(hover_text(&world, object, false, &text), text);
    restrict(&mut world, "@shownames=n");
    let shown = hover_text(&world, object, false, &text);
    assert!(!shown.contains("/mention"), "{shown}");
    assert!(shown.starts_with("ask @"), "{shown}");
}

/// LLHUDText::setString filters a text when it comes, and
/// LLHUDText::refreshAllObjectText again only when a restriction it follows
/// comes or goes: another rule changes nothing, a new text is filtered.
#[test]
fn a_floating_text_is_filtered_when_it_comes_and_when_a_followed_restriction_toggles() {
    let mut world = demo_world();
    let (_, name) = near(&mut world);
    let text = format!("Hello {name}");
    let object = texted(&mut world, &text);
    assert_eq!(hover_text(&world, object, false, &text), text);
    // the names to hide changed, no followed restriction did: the text
    // keeps what it showed
    world.rlva_hover_privacy = world.rlva_text_filter(true);
    assert_eq!(hover_text(&world, object, false, &text), text, "filtered only when it came");
    restrict(&mut world, "@fly=n");
    world.rlva_hover_privacy = world.rlva_text_filter(true);
    assert_eq!(hover_text(&world, object, false, &text), text, "@fly is not followed");
    // a new text is filtered as it comes
    let other = format!("{text}!");
    assert!(!hover_text(&world, object, false, &other).contains(&name));
    // @shownearby comes: every text filtered again
    restrict(&mut world, "@shownearby=n");
    assert!(!hover_text(&world, object, false, &text).contains(&name));
    restrict(&mut world, "@shownearby=y");
    assert_eq!(hover_text(&world, object, false, &text), text, "and again when it goes");
}

/// The panels that name an object by its floating text (the photo
/// isolation, the build replace tool) show what the text shows: nothing
/// under @showhovertextworld (RlvActions::canShowHoverText), the names
/// hidden under @shownames.
#[test]
fn an_object_named_by_its_floating_text_follows_the_hover_text_restrictions() {
    let mut world = demo_world();
    let (_, name) = near(&mut world);
    let object = texted(&mut world, &format!("{name} stall\nsecond line"));
    let tool = crate::build::BuildTool::default();
    assert_eq!(crate::build::replace::object_name(&tool, &world, object), format!("{name} stall"));
    restrict(&mut world, "@shownames=n");
    let shown = crate::build::replace::object_name(&tool, &world, object);
    assert!(!shown.contains(&name), "{shown}");
    restrict(&mut world, "@showhovertextworld=n");
    assert_eq!(hover_text_title(&world, object), None);
    assert_eq!(
        crate::build::replace::object_name(&tool, &world, object),
        aurora_i18n::tr!("replace-unnamed")
    );
}
