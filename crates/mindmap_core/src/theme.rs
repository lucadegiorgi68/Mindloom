//! Themes: the colours handed out to branches and central ideas, with a ground
//! that goes with them.
use crate::canvas::Pattern;
use crate::model::MindMap;

/// Theme of a new map, and of files that do not say.
pub const CLASSIC: &str = "Classic";

#[derive(Debug)]
pub struct Theme {
    pub name: &'static str,
    /// Handed out to the main branches, in turn.
    pub branches: [&'static str; 8],
    /// Frame of the first central idea.
    pub first: &'static str,
    /// Frames of the second, third... central ideas, so each one reads as its
    /// own centre.
    pub central: [&'static str; 5],
    /// Colour of the canvas. None for that of the mode, light or dark.
    pub canvas: Option<&'static str>,
    pub pattern: Pattern,
}

/// Within a theme all the colours differ, so that going to another theme and
/// back gives the same map.
pub const THEMES: [Theme; 6] = [
    Theme {
        name: CLASSIC,
        branches: [
            "#ff6b6b", "#ffa500", "#f5c400", "#7bd44a", "#19c3c3", "#2f9bff", "#9b6bff", "#ee6fd0",
        ],
        first: "#00b4f0",
        central: ["#8e5cf7", "#1fa971", "#ff7a1a", "#e5389b", "#4a6cf7"],
        canvas: None,
        pattern: Pattern::None,
    },
    Theme {
        name: "Meadow",
        branches: [
            "#4f9d4a", "#c99a2a", "#c8643c", "#2f8573", "#8fa32b", "#a8763e", "#62a862", "#b5493f",
        ],
        first: "#3d8b57",
        central: ["#a65a2e", "#7a8f2a", "#2b7f8c", "#b8821c", "#8a5a83"],
        canvas: Some("#eef6ec"),
        pattern: Pattern::None,
    },
    Theme {
        name: "Harbour",
        branches: [
            "#2f6fd0", "#16a3a3", "#f0705a", "#1f4e8c", "#3f9fd8", "#d08a34", "#5b6fd6", "#c9506e",
        ],
        first: "#1377b8",
        central: ["#e2604c", "#0f8a80", "#3a55b0", "#c47a22", "#7a5ac0"],
        canvas: Some("#ebf1fb"),
        pattern: Pattern::None,
    },
    Theme {
        name: "Paper",
        branches: [
            "#9c4a43", "#b98536", "#6f7f3a", "#3f7a6c", "#3f6388", "#6c5589", "#9a5478", "#7a6552",
        ],
        first: "#34495e",
        central: ["#8a3b3b", "#4d6b4a", "#8a6426", "#5a4a7a", "#2f6a78"],
        canvas: Some("#fbf4e6"),
        pattern: Pattern::Lines,
    },
    Theme {
        name: "Dusk",
        branches: [
            "#ff8fab", "#ffb38a", "#c9a0ff", "#ffd479", "#8fc7ff", "#f58fe0", "#a8e0c0", "#ff9d9d",
        ],
        first: "#ffa3c4",
        central: ["#b79bff", "#ffc29a", "#8fd6e8", "#ffe08f", "#e0a0d0"],
        canvas: Some("#2c2336"),
        pattern: Pattern::None,
    },
    Theme {
        name: "Midnight",
        branches: [
            "#ff7a7a", "#ffb347", "#ffe066", "#8be36b", "#4de3d6", "#6bb8ff", "#b394ff", "#ff8ae0",
        ],
        first: "#3fcbff",
        central: ["#a47cff", "#4fe0a0", "#ff9a55", "#ff6fb5", "#7f9bff"],
        canvas: Some("#1b2740"),
        pattern: Pattern::Dots,
    },
];

pub(crate) fn default_theme() -> String {
    CLASSIC.to_string()
}

pub(crate) fn is_classic(name: &String) -> bool {
    name == CLASSIC
}

pub fn find(name: &str) -> Option<&'static Theme> {
    THEMES.iter().find(|t| t.name == name)
}

impl Theme {
    fn colors(&self) -> impl Iterator<Item = &'static str> {
        let all = self.branches.into_iter().chain([self.first]);
        all.chain(self.central)
    }

    /// The colour with the same place in this theme, for one of `from`. Any
    /// other colour stays.
    fn recolor(&self, from: &Theme, color: &mut Option<String>) {
        let Some(c) = color else { return };
        let mut pairs = from.colors().zip(self.colors());
        if let Some((_, new)) = pairs.find(|(old, _)| old.eq_ignore_ascii_case(c)) {
            *c = new.to_string();
        }
    }
}

impl MindMap {
    /// The theme of the map. One this version does not know counts as Classic,
    /// but its name is kept.
    pub fn palette(&self) -> &'static Theme {
        find(&self.theme).unwrap_or(&THEMES[0])
    }

    /// Colour of the main branch in this place.
    pub(crate) fn branch_color(&self, slot: usize) -> String {
        let all = self.palette().branches;
        all[slot % all.len()].to_string()
    }

    /// Colour of the next central idea after the first.
    pub(crate) fn central_color(&self) -> String {
        let all = self.palette().central;
        all[self.extra_roots.len() % all.len()].to_string()
    }

    /// Turns the colours of the theme of `self` into those of `to`.
    pub(crate) fn recolor(&mut self, to: &Theme) {
        let from = self.palette();
        let nodes = self.nodes.values_mut().map(|n| &mut n.color);
        for c in nodes.chain(self.links.iter_mut().map(|l| &mut l.color)) {
            to.recolor(from, c);
        }
    }

    /// Gives the map the colours, the ground and the pattern of a theme. One
    /// with a ground of its own also sets light or dark. None if there is no
    /// such theme, or if nothing changes.
    pub fn set_theme(&mut self, name: &str) -> Option<()> {
        let to = find(name)?;
        let dark = self.dark_mode;
        let same = self.theme == name;
        self.recolor(to);
        self.theme = name.to_string();
        let ground = self.set_canvas(to.canvas.map(String::from), to.pattern);
        if to.canvas.is_some() {
            self.dark_mode = self.on_dark();
        }
        (!same || ground || dark != self.dark_mode).then_some(())
    }
}
