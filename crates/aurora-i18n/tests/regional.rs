use aurora_i18n::{key_of, language, lookup, select, text, tr};

#[test]
fn australian_english_inherits_british_then_american_english() {
    select("en-AU", None);

    assert_eq!(language(), "en-AU");
    for (key, label) in [("inventory-tab-favorites", "Favourites"), ("common-cancel", "Cancel")] {
        assert_eq!(text(key), label);
        assert_eq!(lookup(key), Some(label));
        assert_eq!(key_of(text(key)), Some(key));
    }
    assert_eq!(
        tr!("landmark-star-in-favorites", name = "Home"),
        "In Favourites: Home\nClick to edit it"
    );
    assert_eq!(tr!("language-item-count", count = 2), "2 items");
}
