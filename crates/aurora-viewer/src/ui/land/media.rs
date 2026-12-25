// Original copyright notices of the code this file ports or follows, from the
// Second Life viewer and Firestorm sources (indra/):
//   newview/llfloaterurlentry.cpp, newview/llfloaterurlentry.h,
//   newview/llmimetypes.cpp, newview/llmimetypes.h,
//   newview/llpanellandmedia.cpp, newview/llpanellandmedia.h
//     Copyright (C) 2010, Linden Research, Inc.
//     originally LGPL 2.1 only
// Firestorm's changes to these sources: Copyright (C) The Phoenix Firestorm
// Project, Inc. Translated to Rust and modified by the Aurora Viewer
// contributors from October 2026 on (dates in the Git history). LGPL 2.1 code
// is distributed here under GPL-3.0-or-later.
// See NOTICE.md.

//! "Media" (LLPanelLandMedia: refresh, populateMIMECombo, onCommitType,
//! onCommitAny; LLFloaterURLEntry for the home page) and the MIME widget
//! sets of mime_types.xml (LLMIMETypes).

/// Widget sets in the combo's order (sorted by name, "none" last), with
/// their label, default type, allow_resize and allow_looping.
pub(super) fn widgets() -> [(&'static str, &'static str, &'static str, bool, bool); 5] {
    [
        ("audio", aurora_i18n::tr!("common-sound"), "audio/*", false, true),
        ("image", aurora_i18n::tr!("common-image"), "image/*", false, false),
        ("movie", aurora_i18n::tr!("ui-land-media-movie"), "video/*", false, true),
        ("web", aurora_i18n::tr!("ui-land-media-web-browser"), "text/html", true, false),
        ("none", aurora_i18n::tr!("ui-land-media-no-contents"), "none/none", false, false),
    ]
}

/// LLMIMETypes::widgetType: exact match in mime_types.xml, else "none".
pub(super) fn widget_type(mime: &str) -> &'static str {
    match mime {
        "audio/*" | "application/ogg" | "audio/mid" | "audio/mpeg" | "audio/x-aiff" | "audio/x-wav" => "audio",
        "video/*"
        | "video/vnd.secondlife.qt.legacy"
        | "application/smil"
        | "application/octet-stream"
        | "video/mpeg"
        | "video/mp4"
        | "video/x-flv"
        | "video/quicktime"
        | "video/x-ms-asf"
        | "video/x-ms-wmv"
        | "video/x-msvideo" => "movie",
        "image/*"
        | "application/pdf"
        | "application/postscript"
        | "application/rtf"
        | "application/x-director"
        | "image/bmp"
        | "image/gif"
        | "image/jpeg"
        | "image/png"
        | "image/svg+xml"
        | "image/tiff" => "image",
        "text/html" | "application/javascript" | "application/xhtml+xml" => "web",
        "text/plain" | "text/xml" => "text",
        _ => "none",
    }
}

/// The widget set of a MIME type: (key, label, default type, allow_resize,
/// allow_looping).
pub(super) fn widget(mime: &str) -> Option<(&'static str, &'static str, &'static str, bool, bool)> {
    let w = widget_type(mime);
    widgets().into_iter().find(|x| x.0 == w)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_types_like_mime_types_xml() {
        assert_eq!(widget_type("text/html"), "web");
        assert_eq!(widget_type("video/mp4"), "movie");
        assert_eq!(widget_type("video/vnd.secondlife.qt.legacy"), "movie");
        assert_eq!(widget_type("image/png"), "image");
        assert_eq!(widget_type("text/plain"), "text");
        // no wildcard matching: unknown types are "none"
        assert_eq!(widget_type("video/webm"), "none");
        assert!(widget("text/html").is_some_and(|w| w.3 && !w.4));
    }
}
