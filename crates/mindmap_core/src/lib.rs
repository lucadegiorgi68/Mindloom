//! Mindloom core: document model, organic geometry, layout, history.
//! No UI code lives here, so everything is unit testable.
pub mod branches;
pub mod content;
pub mod font_metrics;
pub mod fonts;
pub mod formula;
pub mod geom;
pub mod history;
pub mod layout;
pub mod links;
pub mod model;
pub mod organic;
pub mod rich;
pub mod scene;

pub use branches::Direction;
pub use formula::FormulaRender;
pub use geom::{Pt, Rect};
pub use history::Document;
pub use model::{
    BranchStyle, FreeImage, ImageAsset, Link, LinkArrow, LinkStyle, MindMap, Node, NodeId,
    NodeImage, Shape, Side,
};
pub use scene::{build_scene, Scene};
