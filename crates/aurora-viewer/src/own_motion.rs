// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llagent.cpp, newview/llagent.h, llcharacter/llanimationstates.cpp,
//   newview/lldrawable.cpp, newview/lldrawable.h, newview/llviewerinput.cpp,
//   newview/llviewermessage.cpp, newview/llviewerobject.cpp,
//   newview/llviewerobject.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The stock motions the simulator plays on our avatar
//! (indra/llcharacter/llanimationstates.cpp), by the names the code uses.

use uuid::Uuid;

pub const ANIM_WALK: Uuid = uuid::uuid!("6ed24bd8-91aa-4b12-ccc7-c97c857ab4e0");
pub const ANIM_RUN: Uuid = uuid::uuid!("05ddbff8-aaa9-92a1-2b74-8fe77a29b445");
pub const ANIM_CROUCHWALK: Uuid = uuid::uuid!("47f5f6fb-22e5-ae44-f871-73aaaf4a6022");
pub const ANIM_FLY: Uuid = uuid::uuid!("aec4610c-757f-bc4e-c092-c6e9caf18daf");
pub const ANIM_HOVER: Uuid = uuid::uuid!("4ae8016b-31b9-03bb-c401-b1ea941db41d");
pub const ANIM_HOVER_UP: Uuid = uuid::uuid!("62c5de58-cb33-5743-3d07-9e4cd4352864");
pub const ANIM_HOVER_DOWN: Uuid = uuid::uuid!("20f063ea-8306-2562-0b07-5c853b37b31e");
pub const ANIM_STAND: Uuid = uuid::uuid!("2408fe9e-df1d-1d7d-f4ff-1384fa7b350f");
