//! What the Aurora build window shows, and in which order: the two option
//! columns, the side settings and the two button bars.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    MoveMode,
    RotateMode,
    StretchMode,
    AlignMode,
    Face,
    StretchTextures,
    Linked,
    ScaleBoth,
    RootAxis,
    Snap,
    Highlight,
    Probes,
    OwnedOnly,
    MovableOnly,
    Surrounding,
    ShowDetailedSelection,
    OccludeSelection,
    LandGroup,
    FollowEdit,
    WheelOnHover,
    General,
    Shape,
    Materials,
    Features,
    Contents,
    Camera,
    Grab,
    Edit,
    Create,
    Land,
}

/// The options above the editor, line by line, in two columns.
pub const OPTIONS: [[Item; 2]; 6] = [
    [Item::MoveMode, Item::ScaleBoth],
    [Item::RotateMode, Item::StretchTextures],
    [Item::StretchMode, Item::Snap],
    [Item::Face, Item::RootAxis],
    [Item::AlignMode, Item::Highlight],
    [Item::Linked, Item::Probes],
];

/// The side settings' switches (the gear).
pub const SETTINGS: [Item; 8] = [
    Item::OwnedOnly,
    Item::MovableOnly,
    Item::Surrounding,
    Item::ShowDetailedSelection,
    Item::OccludeSelection,
    Item::LandGroup,
    Item::FollowEdit,
    Item::WheelOnHover,
];

/// The sections' buttons, in the bar above the editor.
pub const SECTIONS: [Item; 5] = [Item::General, Item::Shape, Item::Features, Item::Materials, Item::Contents];

/// The tools' buttons, in the bar at the bottom of the window.
pub const TOOLS: [Item; 5] = [Item::Camera, Item::Grab, Item::Edit, Item::Create, Item::Land];

/// Where an item shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panel {
    Options,
    Settings,
    Sections,
    Tools,
}
