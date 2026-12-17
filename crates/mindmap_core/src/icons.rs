//! Filled frames, and the icons beside the text: which there are, and what a
//! node keeps of the one it shows. Their drawings are the files of
//! `ui/vendor/lucide`, unchanged; the choice and the groups are ours.
use crate::model::{MindMap, NodeId, Shape};
use serde::{Deserialize, Serialize};

/// What is inside the frame of a node.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fill {
    #[default]
    None,
    /// A light tint of the colour of the node.
    Soft,
    /// The colour of the node.
    Solid,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum IconPlace {
    /// To the left of the text.
    #[default]
    Left,
    Above,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum IconSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl IconSize {
    /// Side of the icon, in sizes of the text.
    pub fn scale(self) -> f32 {
        match self {
            IconSize::Small => 1.1,
            IconSize::Medium => 1.6,
            IconSize::Large => 2.6,
        }
    }
}

/// The icon of a node. A name that is not in the catalogue, from a newer
/// version or a damaged file, is kept as it is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeIcon {
    pub name: String,
    #[serde(default)]
    pub place: IconPlace,
    #[serde(default)]
    pub size: IconSize,
}

/// Side of the square every icon is drawn in.
pub const ICON_GRID: f32 = 24.0;

pub struct IconInfo {
    /// Name stored in map files and searched in the picker.
    pub name: &'static str,
    /// The whole file.
    svg: &'static str,
}

impl IconInfo {
    /// The shapes of the icon, without the `<svg>` around them. They are lines
    /// 2 wide with round ends and no fill, in a square of side `ICON_GRID`.
    pub fn body(&self) -> String {
        let inside = self.svg.split_once('>').map_or("", |(_, rest)| rest);
        let inside = inside.split_once("</svg>").map_or("", |(shapes, _)| shapes);
        inside.lines().map(str::trim).collect()
    }
}

pub struct IconGroup {
    pub name: &'static str,
    pub icons: &'static [IconInfo],
}

macro_rules! group {
    ($group:literal: $($name:literal)+) => {
        IconGroup {
            name: $group,
            icons: &[$(IconInfo {
                name: $name,
                svg: include_str!(concat!("../../../ui/vendor/lucide/", $name, ".svg")),
            }),+],
        }
    };
}

pub const ICONS: &[IconGroup] = &[
    group!("Study":
        "book" "book-open" "graduation-cap" "pencil" "notebook-pen" "library"
        "school" "microscope" "flask-conical" "atom" "calculator" "lightbulb"
        "brain" "languages" "palette" "file-music"
    ),
    group!("Work":
        "briefcase" "building" "file-text" "folder" "clipboard-list" "chart-column"
        "chart-line" "chart-pie" "presentation" "wallet" "coins" "banknote"
        "handshake" "megaphone" "printer" "mail" "phone" "message-circle" "laptop"
        "wrench" "hammer" "settings"
    ),
    group!("Time":
        "clock" "calendar-days" "alarm-clock" "hourglass" "timer" "sunrise" "sun"
        "moon"
    ),
    group!("People":
        "user" "users" "baby" "face-slightly-smiling" "face-neutral"
        "face-slightly-frowning" "heart" "thumbs-up" "thumbs-down" "hand" "eye"
        "ear" "crown"
    ),
    group!("Places and travel":
        "house" "map" "map-pin" "globe" "plane" "car" "bus" "ship" "tent" "mountain"
        "waves-horizontal" "factory" "store" "landmark" "compass"
    ),
    group!("Health":
        "hospital" "heart-pulse" "stethoscope" "pill" "syringe" "dumbbell" "apple"
        "salad" "bed" "activity"
    ),
    group!("Nature":
        "leaf" "flower-2" "tree-pine" "sprout" "dog" "cat" "bird" "fish"
        "cloud-rain" "snowflake" "flame" "droplet"
    ),
    group!("Leisure":
        "coffee" "utensils" "cake" "gift" "shopping-cart" "camera" "film"
        "gamepad-2" "headphones" "trophy"
    ),
    group!("Signs":
        "star" "flag" "check" "x" "circle-question-mark" "info" "ban" "target"
        "bookmark" "pin" "bell" "link" "key" "lock" "shield" "zap" "rocket" "puzzle"
        "search" "trash"
    ),
];

pub fn find(name: &str) -> Option<&'static IconInfo> {
    ICONS.iter().flat_map(|g| g.icons).find(|i| i.name == name)
}

impl MindMap {
    /// The icon a node shows. A picture takes its place.
    pub fn shown_icon(&self, id: NodeId) -> Option<&NodeIcon> {
        if self.node_image_size(id).is_some() {
            return None;
        }
        self.nodes.get(&id)?.icon.as_ref()
    }

    /// Fills the frame of a node. False if it has no frame, or that fill.
    pub fn set_fill(&mut self, id: NodeId, fill: Fill) -> bool {
        match self.nodes.get_mut(&id) {
            Some(n) if n.shape != Shape::None && n.fill != fill => {
                n.fill = fill;
                true
            }
            _ => false,
        }
    }

    /// Gives a node an icon, or takes it away. False if nothing changes, or
    /// if the node has a picture.
    pub fn set_icon(&mut self, id: NodeId, icon: Option<NodeIcon>) -> bool {
        if self.node_image_size(id).is_some() {
            return false;
        }
        match self.nodes.get_mut(&id) {
            Some(n) if n.icon != icon => {
                n.icon = icon;
                true
            }
            _ => false,
        }
    }
}
