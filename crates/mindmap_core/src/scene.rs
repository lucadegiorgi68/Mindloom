//! A Scene is everything the renderer needs, already laid out and shaped.
//! The frontend (or the SVG exporter) only draws it.
use crate::branch_label::{self, SceneLabel};
use crate::canvas::SceneCanvas;
use crate::content::{self, Run};
use crate::curve::branch_curve;
use crate::geom::{Pt, Rect};
use crate::icons::{self, Fill};
use crate::layout::{
    arrange, icon_rect, image_pad, label_rect, place_runs, sign_rects, text_area, text_baseline,
    text_rect, Places, TEXT_SLACK,
};
use crate::links::link_geometry;
use crate::model::{BranchStyle, LinkArrow, LinkStyle, MindMap, NodeId, Shape, Side, LINK_GREY};
use crate::organic;
use crate::shadow::{Shades, Shadows};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneNode {
    pub id: NodeId,
    pub text: String,
    pub rect: Rect,
    pub shape: Shape,
    pub color: String,
    pub font_size: f32,
    /// CSS font-family stack for this node.
    pub font_stack: String,
    pub font: String,
    pub bold: bool,
    pub italic: bool,
    #[serde(default)]
    pub underline: bool,
    #[serde(default)]
    pub strike: bool,
    pub collapsed: bool,
    pub has_children: bool,
    /// Smooth SVG path of the marker frame, relative to the node centre.
    pub frame: String,
    /// Baseline of the last text line, absolute y.
    pub text_baseline: f32,
    /// Middle of the lines of a plain text, absolute x.
    pub text_x: f32,
    /// SVG path data relative to the node centre (Cloud and Bubble shapes).
    pub shape_path: Option<String>,
    /// Filter for the shadow of the frame, in `SceneShadows`: a filled copy of
    /// the frame with this filter goes behind it. None without a frame.
    #[serde(default)]
    pub shadow: Option<String>,
    /// True for every central idea (a node with no parent).
    pub central: bool,
    /// Which side of its central idea the node hangs on.
    pub side: Side,
    /// The picture this node shows, with the rectangle it fills (absolute).
    #[serde(default)]
    pub image: Option<SceneImage>,
    /// Colour behind the text, with the area it fills (absolute).
    #[serde(default)]
    pub background: Option<SceneBackground>,
    /// What fills the frame. None without a frame.
    #[serde(default)]
    pub fill: Option<SceneFill>,
    #[serde(default)]
    pub icon: Option<SceneIcon>,
    /// Signs for the note and the web address, after the text.
    #[serde(default)]
    pub signs: Vec<SceneSign>,
    /// Text and formulas one by one, already placed. Only for a label with
    /// formulas, mixed styles, lists or aligned lines: when not empty, it is
    /// drawn instead of `text`.
    #[serde(default)]
    pub runs: Vec<Run>,
    /// The handle for the width of the text. None for a caption and without
    /// text.
    #[serde(default)]
    pub wrap: Option<SceneWrap>,
}

/// The text of a node as it is seen, and how wide it can be made, in units of
/// the canvas.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneWrap {
    pub rect: Rect,
    /// Narrowest it can be, and widest: on lines that never break.
    pub least: f32,
    pub most: f32,
    /// The largest width chosen by hand, if any. The text can be narrower.
    pub limit: Option<f32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneBackground {
    pub rect: Rect,
    pub color: String,
    /// Colour of the text on it, whatever the mode of the map.
    pub text_color: String,
    /// Filter that adds its shadow.
    #[serde(default)]
    pub shadow: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneFill {
    pub color: String,
    /// Colour of what is on it: the icon, and the text unless it has a
    /// background of its own.
    pub text_color: String,
}

/// An icon ready to draw. The shapes are in the catalogue, by name.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneIcon {
    pub name: String,
    pub rect: Rect,
    pub color: String,
    /// False for a name the catalogue lacks: an empty dashed square.
    pub known: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SignKind {
    Note,
    Web,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneSign {
    pub kind: SignKind,
    pub rect: Rect,
    pub color: String,
    /// The drawing, by its name in the catalogue of icons.
    pub icon: String,
    /// The whole note, or the address.
    pub text: String,
}

/// One of the three parts, from 0 to 255, of a `#rrggbb` colour.
fn channel(hex: &str, i: usize) -> f32 {
    let byte = hex
        .get(1 + i * 2..3 + i * 2)
        .and_then(|h| u8::from_str_radix(h, 16).ok());
    byte.unwrap_or(255) as f32
}

/// A colour with a part, from 0 to 1, of another one.
pub(crate) fn mix(ground: &str, color: &str, part: f32) -> String {
    let mix = |i| {
        let (a, b) = (channel(ground, i), channel(color, i));
        (a + (b - a) * part).round() as u8
    };
    format!("#{:02x}{:02x}{:02x}", mix(0), mix(1), mix(2))
}

fn fill_of(map: &MindMap, id: NodeId) -> Option<SceneFill> {
    let n = &map.nodes[&id];
    if n.shape == Shape::None {
        return None;
    }
    let color = match n.fill {
        Fill::None => return None,
        Fill::Soft => {
            let part = if map.on_dark() { 0.32 } else { 0.24 };
            mix(map.ground(), &map.color_of(id), part)
        }
        Fill::Solid => map.color_of(id),
    };
    Some(SceneFill {
        text_color: ink_on(&color).to_string(),
        color,
    })
}

/// Text colours for a light and for a dark ground.
pub const INK_DARK: &str = "#333333";
pub const INK_LIGHT: &str = "#eceff4";

/// The text colour that reads better on a `#rrggbb` ground.
pub(crate) fn ink_on(ground: &str) -> &'static str {
    let luminance = |hex: &str| -> f32 {
        let linear = |i: usize| {
            let c = channel(hex, i) / 255.0;
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(0) + 0.7152 * linear(1) + 0.0722 * linear(2)
    };
    let contrast = |ink: &str| {
        let (a, b) = (luminance(ground), luminance(ink));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    };
    if contrast(INK_DARK) >= contrast(INK_LIGHT) {
        INK_DARK
    } else {
        INK_LIGHT
    }
}

/// A picture ready to draw. The bytes are fetched separately by asset id, so
/// they do not travel with every scene.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneImage {
    pub asset: u64,
    /// Fingerprint of the picture, for caching.
    pub key: u64,
    pub rect: Rect,
    /// Filter that adds its shadow.
    #[serde(default)]
    pub shadow: Option<String>,
}

/// A picture placed on the canvas on its own.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneFreeImage {
    pub id: u64,
    pub asset: u64,
    pub key: u64,
    pub rect: Rect,
    /// Filter that adds its shadow.
    #[serde(default)]
    pub shadow: Option<String>,
}

/// The shadows chosen for the map, and the SVG filters that draw them, which
/// the things that cast one name.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SceneShadows {
    pub kind: Shadows,
    pub filters: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneBranch {
    pub from: NodeId,
    pub to: NodeId,
    pub color: String,
    pub style: BranchStyle,
    pub outline: Vec<Pt>,
    pub centerline: Vec<Pt>,
    pub width: f32,
    /// Ends of the curve, without the underline.
    pub start: Pt,
    pub end: Pt,
    /// The two points to drag to bend the branch. None for a straight one.
    pub dots: Option<[Pt; 2]>,
    /// The middle of the curve, where a label is written.
    pub middle: Pt,
    /// The words along it.
    #[serde(default)]
    pub label: Option<SceneLabel>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SceneLink {
    pub id: u64,
    pub from: NodeId,
    pub to: NodeId,
    pub style: LinkStyle,
    pub arrow: LinkArrow,
    pub color: String,
    pub width: f32,
    /// Visible part of the curve as SVG path data (absolute coordinates).
    pub path: String,
    /// Arrowhead polygons, empty when absent.
    pub arrow_end: Vec<Pt>,
    pub arrow_start: Vec<Pt>,
    /// Current bow of the curve (fraction of its length), for the bend handle.
    pub bend: f32,
    /// Midpoint of the curve, where the bend handle sits.
    pub mid: Pt,
    /// Centres of the two visible nodes the link attaches to.
    pub ca: Pt,
    pub cb: Pt,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Scene {
    pub nodes: Vec<SceneNode>,
    pub branches: Vec<SceneBranch>,
    pub links: Vec<SceneLink>,
    /// Free pictures, drawn behind the nodes.
    #[serde(default)]
    pub images: Vec<SceneFreeImage>,
    pub bounds: Rect,
    pub dark_mode: bool,
    pub canvas: SceneCanvas,
    #[serde(default)]
    pub shadows: SceneShadows,
}

pub fn build_scene(map: &MindMap) -> Scene {
    let places = arrange(map);
    let mut nodes = vec![];
    let mut branches = vec![];
    let mut shades = map.shades();

    fn walk(
        map: &MindMap,
        id: NodeId,
        places: &Places,
        nodes: &mut Vec<SceneNode>,
        branches: &mut Vec<SceneBranch>,
        shades: &mut Shades,
    ) {
        let n = &map.nodes[&id];
        let r = places.rects[&id];
        let color = map.color_of(id);
        let seed = id.wrapping_mul(0x2545_F491_4F6C_DD1D);
        let framed_node = n.shape != Shape::None;
        let image = map.node_image_size(id).map(|(iw, ih)| {
            let pad = image_pad(framed_node);
            let asset = n.image.as_ref().map_or(0, |i| i.asset);
            let rect = Rect {
                cx: r.cx,
                cy: r.top() + pad + ih / 2.0,
                w: iw,
                h: ih,
            };
            SceneImage {
                asset,
                key: map.assets.get(&asset).map_or(0, |a| a.key),
                rect,
                // With a frame, the shadow is that of the frame.
                shadow: if framed_node {
                    None
                } else {
                    shades.solid(format!("shade-p{id}"), &rect)
                },
            }
        });
        let area = text_area(map, n, &r);
        let fill = fill_of(map, id);
        let ink = fill
            .as_ref()
            .map_or_else(|| color.clone(), |f| f.text_color.clone());
        let contents = [
            (SignKind::Note, "file-text", &n.note),
            (SignKind::Web, "link", &n.web),
        ];
        let signs = contents
            .into_iter()
            .filter_map(|(kind, icon, text)| Some((kind, icon, text.as_ref()?)))
            .zip(sign_rects(map, n, &r))
            .map(|((kind, icon, text), rect)| SceneSign {
                kind,
                rect,
                color: ink.clone(),
                icon: icon.into(),
                text: text.clone(),
            })
            .collect();
        let icon = map.shown_icon(id).zip(icon_rect(map, n, &r));
        let icon = icon.map(|(i, rect)| SceneIcon {
            name: i.name.clone(),
            rect,
            color: ink.clone(),
            known: icons::find(&i.name).is_some(),
        });
        nodes.push(SceneNode {
            id,
            text: n.text.clone(),
            rect: r,
            shape: n.shape,
            color: color.clone(),
            font_size: n.font_size,
            font_stack: crate::fonts::resolve(&n.font).stack.to_string(),
            font: crate::fonts::resolve(&n.font).name.to_string(),
            bold: n.bold,
            italic: n.italic,
            underline: n.underline,
            strike: n.strike,
            collapsed: n.collapsed,
            has_children: !n.children.is_empty(),
            frame: if n.shape == Shape::Marker {
                organic::smooth_path(&organic::marker_frame(r.w, r.h, seed), 0.0, 0.0, false)
            } else {
                String::new()
            },
            text_baseline: text_baseline(map, n, &area),
            text_x: area.cx,
            shape_path: match n.shape {
                Shape::Cloud => Some(organic::cloud_path(r.w, r.h, seed)),
                Shape::Bubble => Some(organic::bubble_path(r.w, r.h)),
                _ => None,
            },
            shadow: if framed_node {
                shades.frame(format!("shade-n{id}"), &r)
            } else {
                None
            },
            central: n.parent.is_none(),
            side: n.side,
            image,
            background: n.background.as_ref().and_then(|c| {
                let rect = label_rect(map, n, &area)?;
                Some(SceneBackground {
                    rect,
                    shadow: if framed_node {
                        None
                    } else {
                        shades.solid(format!("shade-t{id}"), &rect)
                    },
                    color: c.clone(),
                    text_color: ink_on(c).to_string(),
                })
            }),
            fill,
            icon,
            signs,
            runs: place_runs(map, n, &area),
            wrap: text_rect(map, n, &area).map(|rect| {
                let (least, most) = content::text_widths(map, n);
                SceneWrap {
                    rect,
                    least: least * TEXT_SLACK,
                    most: most * TEXT_SLACK,
                    limit: content::wrap_limit(map, n).map(|l| l * TEXT_SLACK),
                }
            }),
        });
        if n.collapsed {
            return;
        }
        for c in &n.children {
            let (w0, w1) = map.branch_widths(*c);
            if let Some(curve) = branch_curve(map, places, *c) {
                let geom = organic::stroke(
                    curve.points,
                    curve.steps,
                    w0,
                    w1,
                    curve.seed,
                    curve.wobble,
                    curve.run + curve.tail,
                    curve.dir,
                );
                branches.push(SceneBranch {
                    from: id,
                    to: *c,
                    color: map.color_of(*c),
                    style: curve.style,
                    outline: geom.outline,
                    centerline: geom.centerline,
                    width: w0,
                    start: curve.points[0],
                    end: curve.end(),
                    dots: (curve.style != BranchStyle::Straight).then(|| curve.dots()),
                    middle: curve.middle(),
                    label: branch_label::place(map, places, *c),
                });
            }
            walk(map, *c, places, nodes, branches, shades);
        }
    }
    for root in map.roots() {
        walk(map, root, &places, &mut nodes, &mut branches, &mut shades);
    }

    let links = build_links(map, &places.rects);
    let images: Vec<SceneFreeImage> = map
        .free_images
        .iter()
        .filter(|f| map.assets.contains_key(&f.asset))
        .map(|f| {
            let rect = Rect {
                cx: f.x,
                cy: f.y,
                w: f.width,
                h: map.image_height(f.asset, f.width),
            };
            SceneFreeImage {
                id: f.id,
                asset: f.asset,
                key: map.assets[&f.asset].key,
                rect,
                shadow: shades.solid(format!("shade-f{}", f.id), &rect),
            }
        })
        .collect();

    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    let link_pts = links.iter().flat_map(|l| {
        l.arrow_end
            .iter()
            .chain(l.arrow_start.iter())
            .copied()
            .chain(path_points(&l.path))
    });
    for p in link_pts {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    // An automatic branch stays between its nodes; one bent by hand may not.
    let bent = branches
        .iter()
        .filter(|b| map.nodes[&b.to].bend.is_some())
        .flat_map(|b| &b.centerline)
        .chain(branches.iter().filter_map(|b| b.label.as_ref()).flat_map(|l| &l.area));
    for p in bent {
        x0 = x0.min(p.x);
        y0 = y0.min(p.y);
        x1 = x1.max(p.x);
        y1 = y1.max(p.y);
    }
    for n in &nodes {
        x0 = x0.min(n.rect.left());
        y0 = y0.min(n.rect.top());
        x1 = x1.max(n.rect.right());
        y1 = y1.max(n.rect.bottom());
    }
    for f in &images {
        x0 = x0.min(f.rect.left());
        y0 = y0.min(f.rect.top());
        x1 = x1.max(f.rect.right());
        y1 = y1.max(f.rect.bottom());
    }
    let bounds = Rect {
        cx: (x0 + x1) / 2.0,
        cy: (y0 + y1) / 2.0,
        w: x1 - x0,
        h: y1 - y0,
    };
    Scene {
        nodes,
        branches,
        links,
        images,
        bounds,
        dark_mode: map.dark_mode,
        canvas: map.scene_canvas(),
        shadows: SceneShadows {
            kind: map.shadows,
            filters: shades.filters,
        },
    }
}

/// A hidden node (inside a collapsed branch) is represented by its nearest
/// visible ancestor, so links never dangle when a branch is folded.
fn visible_anchor(
    map: &MindMap,
    mut id: NodeId,
    rects: &std::collections::BTreeMap<NodeId, Rect>,
) -> Option<NodeId> {
    loop {
        if rects.contains_key(&id) {
            return Some(id);
        }
        id = map.nodes.get(&id)?.parent?;
    }
}

fn build_links(map: &MindMap, rects: &std::collections::BTreeMap<NodeId, Rect>) -> Vec<SceneLink> {
    let mut out = vec![];
    for l in &map.links {
        let (Some(a), Some(b)) = (
            visible_anchor(map, l.from, rects),
            visible_anchor(map, l.to, rects),
        ) else {
            continue;
        };
        if a == b {
            continue; // both ends sit inside the same folded branch
        }
        let width = 3.0;
        let seed = l.id.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x51;
        let Some(g) = link_geometry(&rects[&a], &rects[&b], l.bend, seed, width, l.arrow) else {
            continue;
        };
        let path = g
            .points
            .iter()
            .enumerate()
            .map(|(i, p)| format!("{}{:.1} {:.1}", if i == 0 { "M" } else { "L" }, p.x, p.y))
            .collect::<Vec<_>>()
            .join(" ");
        out.push(SceneLink {
            id: l.id,
            from: l.from,
            to: l.to,
            style: l.style,
            arrow: l.arrow,
            color: l.color.clone().unwrap_or_else(|| LINK_GREY.to_string()),
            width,
            path,
            arrow_end: g.arrow_end,
            arrow_start: g.arrow_start,
            bend: l.bend,
            mid: g.mid,
            ca: Pt::new(rects[&a].cx, rects[&a].cy),
            cb: Pt::new(rects[&b].cx, rects[&b].cy),
        });
    }
    out
}

/// Reads the points back out of the simple "M x y L x y ..." path we emit.
fn path_points(path: &str) -> Vec<Pt> {
    let nums: Vec<f32> = path
        .split(|c: char| c == 'M' || c == 'L' || c.is_whitespace())
        .filter_map(|t| t.parse().ok())
        .collect();
    nums.chunks_exact(2).map(|c| Pt::new(c[0], c[1])).collect()
}
