// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/fscommon.cpp, newview/fscommon.h
//     Copyright (c) 2012 Ansariel Hiller @ Second Life
//     originally LGPL 2.1 only
//   newview/fsfloaterim.cpp, newview/fsfloaterim.h,
//   newview/llfloateremojipicker.cpp, newview/llfloateremojipicker.h,
//   llui/lltexteditor.cpp, llui/lltexteditor.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
//   newview/fsfloaternearbychat.cpp, newview/fsfloaternearbychat.h
//     Copyright (C) 2010, Linden Research, Inc.
//     Copyright (C) 2012, Zi Ree @ Second Life
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! The account's favourite emojis, marked from the right-click menu of an
//! emoji: they have their tab in the picker, which puts a small star on
//! them. An addition of Aurora's: the Legacy Viewer has none. The emoji
//! picked goes in at the caret (LLTextEditor::insertEmoji).

use crossbeam_channel::Sender;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

pub const FILE: &str = "favorite_emojis.json";
/// Favourites kept: two rows of the picker and a bit more.
const MAX: usize = 27;

const VARIATION: char = '\u{FE0F}';
static WRITER: AtomicU64 = AtomicU64::new(0);

/// Whether `c`, followed by `next`, is an emoji worth keeping: what the
/// emoji list knows, without what only counts as one when asked to (© or an
/// arrow in plain text) and without the skin tones, which are not drawn alone.
fn is_emoji(c: char, next: Option<char>) -> bool {
    if ('\u{1F3FB}'..='\u{1F3FF}').contains(&c) {
        return false;
    }
    let text = c.to_string();
    // the list also answers for the bare form of what wants the selector;
    // from U+2600 the picker itself writes them without it (❤)
    emojis::get(&text).is_some_and(|e| e.as_str() == text || next == Some(VARIATION) || c >= '\u{2600}')
}

/// `c` as text: with its selector when it is only an emoji with one (⏱,
/// ©), so that it reads as an emoji again when sent.
fn written(c: char) -> String {
    let mut text = c.to_string();
    if c < '\u{2600}' && emojis::get(&text).is_some_and(|e| e.as_str() != text) {
        text.push(VARIATION);
    }
    text
}

/// A saved list, kept to what can show: a file edited by hand or by an
/// older version never reaches the picker as it is.
fn parsed(bytes: &[u8]) -> Result<Vec<char>, serde_json::Error> {
    let saved: Vec<char> = serde_json::from_slice(bytes)?;
    let mut list = Vec::with_capacity(MAX);
    for c in saved {
        // kept without their selector: `written` puts it back
        if is_emoji(c, Some(VARIATION)) && !list.contains(&c) && list.len() < MAX {
            list.push(c);
        }
    }
    Ok(list)
}

fn read(path: &Path) -> Vec<char> {
    match std::fs::read(path) {
        Ok(bytes) => parsed(&bytes).unwrap_or_else(|error| {
            log::warn!("Cannot read the favourite emojis: {error}");
            Vec::new()
        }),
        Err(error) => {
            if error.kind() != std::io::ErrorKind::NotFound {
                log::warn!("Cannot read the favourite emojis: {error}");
            }
            Vec::new()
        }
    }
}

/// `writer` names its temporary file: a logout's writer may still be
/// finishing as the next login of the account starts its own.
fn write(path: &Path, list: &[char], writer: u64) -> Result<(), Box<dyn std::error::Error>> {
    let bytes = serde_json::to_vec(list)?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension(format!("json.{writer}.tmp"));
    std::fs::write(&temporary, bytes)?;
    std::fs::rename(&temporary, path)?;
    Ok(())
}

/// The account's favourite emojis.
#[derive(Default)]
pub struct Favorites {
    /// Newest first.
    list: Vec<char>,
    /// The writes leave the frame; none in the demo.
    writer: Option<Sender<Vec<char>>>,
    /// The writing thread, waited for when the viewer ends (`finish`).
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Favorites {
    /// The account's list, read at login from its `folder`: a file of a few
    /// dozen bytes.
    pub fn load(folder: &Path) -> Favorites {
        let path = folder.join(FILE);
        let list = read(&path);
        let (writer, writes) = crossbeam_channel::unbounded::<Vec<char>>();
        let id = WRITER.fetch_add(1, Ordering::Relaxed);
        let spawned = std::thread::Builder::new().name("aurora-favorite-emojis".into()).spawn(move || {
            for list in writes {
                if let Err(error) = write(&path, &list, id) {
                    log::warn!("Cannot save the favourite emojis: {error}");
                }
            }
        });
        match spawned {
            Ok(thread) => Favorites {
                list,
                writer: Some(writer),
                thread: Some(thread),
            },
            Err(error) => {
                log::warn!("Favourite emojis are not saved: {error}");
                Favorites {
                    list,
                    ..Favorites::default()
                }
            }
        }
    }

    /// Before the viewer ends: the last list asked for reaches its file,
    /// `timeout` at most (a favourite marked just before quitting is kept).
    pub fn finish(&mut self, timeout: std::time::Duration) {
        // the thread ends once the writes already sent are done
        self.writer = None;
        let Some(thread) = self.thread.take() else { return };
        let start = std::time::Instant::now();
        while !thread.is_finished() {
            if start.elapsed() >= timeout {
                log::warn!("favourite emojis: the last save was not written within {timeout:?}");
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let _ = thread.join();
    }

    /// `AURORA_DEMO_FAVORITE_EMOJIS`: `text`'s emojis, for the run.
    pub fn demo(text: &str) -> Favorites {
        let mut favorites = Favorites::default();
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            if is_emoji(c, chars.peek().copied()) && !favorites.list.contains(&c) {
                favorites.toggle(c);
            }
        }
        favorites
    }

    /// The favourites, newest first.
    pub fn list(&self) -> &[char] {
        &self.list
    }

    /// `c` becomes a favourite, or stops being one.
    pub fn toggle(&mut self, c: char) {
        if self.list.contains(&c) {
            self.list.retain(|known| *known != c);
        } else {
            self.list.insert(0, c);
            self.list.truncate(MAX);
        }
        if let Some(writer) = &self.writer {
            let _ = writer.send(self.list.clone());
        }
    }
}

/// `text` with `emoji` in place of the characters `from..to`.
fn spliced(text: &str, from: usize, to: usize, emoji: &str) -> String {
    let mut out: String = text.chars().take(from).collect();
    out.push_str(emoji);
    out.extend(text.chars().skip(to));
    out
}

/// `c` at the caret of the field `id`, over its selection, and the caret
/// after it: what is typed next follows the emoji. The keyboard stays where
/// it is (a picker kept open with Shift).
pub fn place(ctx: &egui::Context, id: egui::Id, text: &mut String, c: char) {
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    let count = text.chars().count();
    let (from, to) = state.cursor.char_range().map_or((count, count), |r| {
        let (a, b) = (r.primary.index.0.min(count), r.secondary.index.0.min(count));
        (a.min(b), a.max(b))
    });
    let emoji = written(c);
    *text = spliced(text, from, to, &emoji);
    let after = egui::text::CCursor::new(from + emoji.chars().count());
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(after)));
    egui::TextEdit::store_state(ctx, id, state);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_is_no_emoji() {
        assert!(Favorites::demo("a 1 # * © ® ™ → é 日本語 :) ").list().is_empty());
        assert_eq!(
            Favorites::demo("⌚ ©\u{FE0F}").list(),
            ['©', '⌚'],
            "one by itself, or asked to be one"
        );
        assert_eq!(Favorites::demo("❤\u{FE0F}").list(), ['❤']);
        assert_eq!(Favorites::demo("👍🏽").list(), ['👍'], "a skin tone keeps its hand alone");
    }

    #[test]
    fn an_emoji_that_needs_its_selector_survives_the_file_and_the_field() {
        let list = Favorites::demo("⏱\u{FE0F} ↔\u{FE0F} ©\u{FE0F}").list().to_vec();
        assert_eq!(list, ['©', '↔', '⏱']);
        let saved = serde_json::to_vec(&list).expect("a list");
        assert_eq!(parsed(&saved).expect("a list"), list);
        let ctx = egui::Context::default();
        let mut text = String::new();
        place(&ctx, egui::Id::unique("selector"), &mut text, '⏱');
        assert_eq!(text, "⏱\u{FE0F}");
        assert_eq!(written('😂'), "😂");
        assert_eq!(written('❤'), "❤");
    }

    #[test]
    fn a_saved_list_is_kept_to_what_can_show() {
        assert_eq!(parsed("[\"😂\",\"a\",\"😂\",\"👍\"]".as_bytes()).expect("a list"), ['😂', '👍']);
        assert!(parsed(b"{").is_err());
    }

    /// A favourite marked just before quitting is in its file once `finish`
    /// returns, written by the thread.
    #[test]
    fn the_last_list_is_written_before_the_viewer_ends() {
        let folder = std::env::temp_dir().join(format!("aurora-favorite-emojis-finish-{}", std::process::id()));
        let mut favorites = Favorites::load(&folder);
        favorites.toggle('⭐');
        favorites.finish(std::time::Duration::from_secs(5));
        assert_eq!(read(&folder.join(FILE)), ['⭐']);
        let _ = std::fs::remove_dir_all(&folder);
        assert!(read(&folder.join(FILE)).is_empty());
    }

    #[test]
    fn a_pick_goes_at_the_caret_and_over_the_selection() {
        assert_eq!(spliced("héllo", 2, 2, "😂"), "hé😂llo");
        assert_eq!(spliced("héllo", 1, 4, "😂"), "h😂o");
        assert_eq!(spliced("", 0, 0, "😂"), "😂");
    }

    /// A pick of the emoji picker: the caret follows the emoji, so what is
    /// typed next comes after it (it stayed before the emoji, which went to
    /// the end of the text whatever the caret). The keyboard is left where
    /// it is: Shift keeps the picker open.
    #[test]
    fn a_placed_emoji_takes_the_caret_after_it_and_leaves_the_keyboard() {
        let ctx = egui::Context::default();
        let id = egui::Id::unique("field");
        let caret = |ctx: &egui::Context| {
            egui::TextEdit::load_state(ctx, id)
                .and_then(|state| state.cursor.char_range())
                .map(|range| (range.primary.index.0, range.secondary.index.0))
        };
        let at = |index| Some(egui::text::CCursorRange::one(egui::text::CCursor::new(index)));
        // typed to the end, the caret is there
        let mut state = egui::TextEdit::load_state(&ctx, id).unwrap_or_default();
        state.cursor.set_char_range(at(5));
        egui::TextEdit::store_state(&ctx, id, state);
        let mut text = "hello".to_owned();
        place(&ctx, id, &mut text, '😂');
        assert_eq!(text, "hello😂");
        assert_eq!(caret(&ctx), Some((6, 6)), "the caret is after the emoji");
        place(&ctx, id, &mut text, '👍');
        assert_eq!(text, "hello😂👍");
        assert_eq!(caret(&ctx), Some((7, 7)));
        // in the middle of the text, the emoji goes at the caret
        let mut state = egui::TextEdit::load_state(&ctx, id).unwrap_or_default();
        state.cursor.set_char_range(at(2));
        egui::TextEdit::store_state(&ctx, id, state);
        place(&ctx, id, &mut text, '🔥');
        assert_eq!(text, "he🔥llo😂👍");
        assert_eq!(caret(&ctx), Some((3, 3)));
        assert!(!ctx.memory(|m| m.has_focus(id)), "the keyboard is not taken");
    }

    #[test]
    fn favorites_are_bounded_and_marked_twice_they_go() {
        let chars: Vec<char> = emojis::iter()
            .filter_map(|e| super::super::single_char(e.as_str()))
            .filter(|c| is_emoji(*c, None))
            .take(MAX + 3)
            .collect();
        let mut favorites = Favorites::default();
        for c in &chars {
            favorites.toggle(*c);
        }
        assert_eq!(favorites.list().len(), MAX);
        assert_eq!(favorites.list().first(), chars.last());
        favorites.toggle(chars[chars.len() - 1]);
        assert_eq!(favorites.list().len(), MAX - 1);
        assert!(!favorites.list().contains(&chars[chars.len() - 1]));
    }
}
