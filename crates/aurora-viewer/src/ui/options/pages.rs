//! The pages of the preferences, one module each, in the order of the
//! sidebar. A page declares its rows through `Cx` for one of its tabs.

pub mod accessibility;
pub mod appearance;
pub mod avatars;
pub mod build;
pub mod camera;
pub mod chat;
pub mod confirmations;
pub mod controls;
pub mod graphics;
pub mod inventory;
pub mod layout;
pub mod media;
pub mod network;
pub mod privacy;
pub mod protections;
pub mod proxy;
pub mod rlva;
pub mod shortcuts;
pub mod sound;
pub mod spelling;
pub mod system;

use super::Page;
use super::cx::Cx;

/// The tabs of a page.
pub fn tabs(page: Page) -> Vec<&'static str> {
    match page {
        Page::Graphics => vec![
            aurora_i18n::tr!("ui-options-quality"),
            aurora_i18n::tr!("common-light"),
            aurora_i18n::tr!("ui-options-tab-sky-and-environment"),
            aurora_i18n::tr!("ui-options-tab-reflections-and-water"),
            aurora_i18n::tr!("common-image"),
            aurora_i18n::tr!("ui-options-smoothness"),
            aurora_i18n::tr!("region-parcels"),
            aurora_i18n::tr!("ui-options-tab-ray-tracing"),
        ],
        Page::Camera => vec![
            aurora_i18n::tr!("common-viewpoint"),
            aurora_i18n::tr!("common-behavior"),
            aurora_i18n::tr!("common-mouselook"),
        ],
        Page::Build => vec![
            aurora_i18n::tr!("ui-options-build-new-objects"),
            aurora_i18n::tr!("ui-options-build-tab-editing"),
            aurora_i18n::tr!("common-scripts"),
        ],
        Page::Avatars => vec![
            aurora_i18n::tr!("ui-options-tab-name-tags"),
            aurora_i18n::tr!("ui-options-names"),
            aurora_i18n::tr!("ui-options-look-at-targets"),
            aurora_i18n::tr!("ui-options-aurora-animations"),
        ],
        Page::Chat => vec![
            aurora_i18n::tr!("common-nearby-chat"),
            aurora_i18n::tr!("ui-options-aurora-notifications"),
            aurora_i18n::tr!("ui-options-tab-keywords"),
            aurora_i18n::tr!("ui-options-tab-history"),
            aurora_i18n::tr!("ui-options-tab-away-and-replies"),
            aurora_i18n::tr!("ui-options-groups-and-blocking"),
            aurora_i18n::tr!("ui-options-tab-spelling"),
        ],
        Page::Sound => vec![
            aurora_i18n::tr!("ui-options-volumes"),
            aurora_i18n::tr!("ui-options-interface-sounds"),
            aurora_i18n::tr!("common-voice"),
        ],
        Page::Layout => vec![
            aurora_i18n::tr!("ui-options-tab-bars-and-windows"),
            aurora_i18n::tr!("ui-options-floating-text"),
            aurora_i18n::tr!("ui-options-tab-startup"),
        ],
        Page::Appearance => vec![
            aurora_i18n::tr!("ui-options-font"),
            aurora_i18n::tr!("ui-options-colors"),
            aurora_i18n::tr!("ui-options-interface-colors"),
        ],
        Page::Shortcuts => shortcuts::tabs(),
        _ => vec![page.name()],
    }
}

/// The rows of one tab of a page.
pub fn draw(cx: &mut Cx, page: Page, tab: usize) {
    match page {
        Page::Graphics => graphics::page(cx, tab),
        Page::Camera => camera::page(cx, tab),
        Page::Avatars => avatars::page(cx, tab),
        Page::Build => build::page(cx, tab),
        Page::Chat => chat::page(cx, tab),
        Page::Sound => sound::page(cx, tab),
        Page::Media => media::page(cx),
        Page::Privacy => privacy::page(cx),
        Page::Protections => protections::page(cx),
        Page::Rlva => rlva::page(cx),
        Page::Layout => layout::page(cx, tab),
        Page::Appearance => appearance::page(cx, tab),
        Page::Accessibility => accessibility::page(cx),
        Page::Confirmations => confirmations::page(cx),
        Page::Inventory => inventory::page(cx),
        Page::Controls => controls::page(cx),
        Page::Shortcuts => shortcuts::page(cx, tab),
        Page::System => system::page(cx),
        Page::Network => network::page(cx),
    }
}
