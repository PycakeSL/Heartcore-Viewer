//! Time lock's texts on the clipboard. Windows can keep every copied text in a
//! history (Windows key + V) and send it to the user's other computers: an
//! opened text is left out of both, and a text that was just locked is taken
//! off the clipboard. What the history already holds is the user's to delete.

/// Copy an opened text, out of the history. `false`: not done, copy it as any
/// other text.
#[cfg(windows)]
pub fn copy(text: &str) -> bool {
    use arboard::SetExtWindows;
    let copied = arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set().exclude_from_monitoring().text(text));
    copied.is_ok()
}

/// Empty the clipboard if what it holds is of this text, now locked. Waits for
/// other programs that use the clipboard: never on the frame.
#[cfg(windows)]
pub fn forget(text: &str) {
    let Ok(mut clipboard) = arboard::Clipboard::new() else { return };
    let there = clipboard.get_text().map(zeroize::Zeroizing::new);
    if there.is_ok_and(|there| is_of(&there, text))
        && let Err(error) = clipboard.clear()
    {
        log::warn!("time lock: the clipboard could not be emptied ({error})");
    }
}

#[cfg(not(windows))]
pub fn copy(_text: &str) -> bool {
    false
}
#[cfg(not(windows))]
pub fn forget(_text: &str) {}

/// Whether what was copied is the text, a part of it, or holds all of it.
#[cfg(any(windows, test))]
fn is_of(copied: &str, text: &str) -> bool {
    // a text field has its own line ends
    let plain = |text: &str| zeroize::Zeroizing::new(text.replace("\r\n", "\n").trim().to_owned());
    let (copied, text) = (plain(copied), plain(text));
    !copied.is_empty() && !text.is_empty() && (text.contains(copied.as_str()) || copied.contains(text.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_comes_from_the_text_is_taken_off() {
        let text = "First line\nThe code is 7294";
        for copied in [
            text,
            "First line\r\nThe code is 7294\r\n",
            "7294",
            "Notes\n\nFirst line\nThe code is 7294\nEnd",
        ] {
            assert!(is_of(copied, text), "{copied}");
        }
        for copied in ["", "  \r\n", "7295", "a line of something else"] {
            assert!(!is_of(copied, text), "{copied}");
        }
        assert!(!is_of("something", ""));
    }
}
