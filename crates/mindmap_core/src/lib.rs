//! Mindloom core: document model, organic geometry, layout, history.
//! No UI code lives here, so everything is unit testable.
pub mod branch_label;
pub mod branches;
pub mod canvas;
pub mod content;
pub mod curve;
pub mod font_metrics;
pub mod fonts;
pub mod formula;
pub mod geom;
pub mod history;
pub mod icons;
pub mod layout;
pub mod links;
pub mod model;
pub mod notes;
pub mod organic;
pub mod rich;
pub mod scene;
pub mod search;
pub mod shadow;
pub mod text_size;
pub mod theme;
pub mod thickness;
pub mod width;

pub use branches::Direction;
pub use canvas::Pattern;
pub use curve::Bend;
pub use formula::FormulaRender;
pub use geom::{Pt, Rect};
pub use history::Document;
pub use icons::{Fill, IconPlace, IconSize, NodeIcon};
pub use model::{
    BranchStyle, FreeImage, ImageAsset, Link, LinkArrow, LinkStyle, MapLayout, MindMap, Node, NodeId,
    NodeImage, Shape, Side,
};
pub use scene::{build_scene, Scene};
pub use shadow::Shadows;
