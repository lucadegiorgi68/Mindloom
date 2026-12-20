# Mindloom

Organic mind mapping in Rust, for macOS and Windows. Personal project, clean
room: behaviour is specified in `docs/behaviour_spec.md` and all artwork is original.

The signature feature is the organic drawing: branches taper from thick to thin,
swell and drift slightly (deterministically, so a map always looks the same),
labels ride on underlines that continue the branch, and the central idea is a
hand drawn marker frame whose stroke overshoots its start.

## Menus

The toolbar keeps in sight what is used all the time. The rest is in the File and
Insert menus and in the Map style panel, which has theme, layout, size of all the text,
thickness of the branches, shadows, light or dark, background and pattern. With a node selected, the format bar has the Text, Shape and Branch
panels and the Add menu (image, icon, note, web address).

Menus close after a choice. Panels stay open while you work on the map, until you
press their button again or Esc. From the keyboard, F10 goes to the toolbar and
then to the format bar, and the arrows move from there.

## Links

Select a node and press `L` (or the Link button), then click another node to
draw a curved relation between them. Click a link to choose a solid or dashed
line, arrowheads (none, end, start, both) and a colour; `Delete` removes it.
Links follow their nodes, survive folding, and are exported to SVG and saved in
`.mindloom` files.

With a link selected, drag the dot on its curve to bend it (or drag the curve itself), and drag either end dot onto another node to reattach it. Each drag is one undo step.


## Fonts

Seven open licensed fonts are bundled in `ui/fonts` (SIL Open Font License, see
`ui/fonts/LICENSES.txt`) so maps look the same on every machine: Open Sans,
Montserrat, Lora, Caveat, Patrick Hand, Pacifico and Source Code Pro. The
catalogue lives in `crates/mindmap_core/src/fonts.rs`, which is the only place
to edit to add a font (drop the `.woff2` files in `ui/fonts`, add an entry, and
add the file names to `crates/mindmap_io/src/fontdata.rs`, then rebuild
`crates/mindmap_core/src/font_metrics.rs` with `tools/font_metrics.html`, which
explains how). Each node has its
own font, new branches inherit their parent's font, and exported SVGs embed
just the fonts and weights the map uses.

## Text formatting and background

While editing, select words and use the bar under the editor, or Ctrl or Cmd
with B, I and U: bold, italic, underline, strikethrough, bulleted and numbered
lists. In a list Enter starts the next item, and on an empty item it ends the
list; elsewhere Enter adds a sibling and Shift+Enter a new line. With a node
only selected, the same buttons of the format bar and of its Text panel act on its
whole text.

The same bar sets the font and the size of the selected words, or of what you
type next, and aligns the lines the selection touches to the left, centre or
right. In the format bar, font and alignment apply to the whole text, and A- and
A+ change every size by the same amount, so larger words stay larger.

Background, in the Text panel, puts a colour behind the text, from a
set of soft colours or of your choice, or takes it away. The text turns dark or
light to stay readable.

Everything is saved in the `.mindloom` file and drawn in the SVG export.
Markdown gets the marks and the lists but not fonts, sizes or alignment; OPML
gets the plain text.

## Width of the text

Select a node and drag the small handle at the edge of its text, on the side
away from its branch (a central idea has one on each side): the text gets
narrower and its lines break between words, so the node grows taller. Dragging
back widens it up to its longest line. A double click on the handle gives the
automatic width back. The width is a limit, so a shorter text stays narrow, and
it follows the size of the text. Each drag is one undo step; the width is saved
in the `.mindloom` file and drawn in the SVG export.

## Size of all the text

Text size, in the Map style panel, gives every text of the map the same size: A- and A+
change the number by 2, from 8 to 80, and all the texts take it, central ideas and
larger words included. Formulas and icons follow, and new nodes get that size. Each
press is one undo step. A new map starts with text at 20 and a larger central idea.
The A- and A+ of the format bar still change only the selected node, until the next
use of Text size.

## Files and recovery

Save writes to the file the map came from; Save as (Ctrl or Cmd with Shift and
S) picks another one. The window title shows the file, with a dot in front when
there are unsaved changes; undoing back to the saved state clears it. New, Open,
Import OPML and closing the window then ask whether to save first. The file keys
work while editing too, and the text being typed is included in the save.

A save replaces the file only once it is completely written, and asks first if
something else changed the file in the meantime. While there are unsaved changes
a recovery copy is kept in the app's data folder, every couple of seconds; after
a crash it is offered at the next start. Recent, in the File menu, lists the last
ten files.

In the browser of the dev server there are no files: saving is a download, and
only the mark and the questions apply.

## Formulas

While editing a label, the Formula button writes `\( \)` and the Reaction button
`\(\ce{ }\)`: type LaTeX, or a reaction such as `2H2 + O2 -> 2H2O`, between
them. A preview shows the result, or what is wrong. Formulas can sit in the
middle of text; one alone on its line takes the large style. A dollar sign is
just a dollar sign.

Formulas are typeset by MathJax 3.2.2 with mhchem (Apache 2.0), bundled in
`ui/vendor/mathjax`, so nothing is downloaded. The drawings are checked by Rust,
stored in the `.mindloom` file and embedded in the SVG export. Markdown gets
`$...$`, OPML the source as typed. Accented letters inside `\text{}` use a
system font; outside the formula they use the font of the node.

## Layout

| Path | Purpose |
| --- | --- |
| `crates/mindmap_core` | Document model, organic geometry, layout, undo and redo. No UI. |
| `crates/mindmap_io` | `.mindloom` files, SVG, Markdown and OPML export, OPML import. |
| `crates/mindmap_api` | Command layer (`Session::invoke`) shared by the app and the dev server. |
| `ui/` | Plain HTML, CSS and JS canvas. Draws the scene Rust returns, sends commands back. |
| `src-tauri/` | Desktop shell (Tauri 2). A thin wrapper around `mindmap_api`. |

## Develop

```
cargo test                                              # 280 tests
cargo run -p mindmap_api --example dev_server           # UI at http://127.0.0.1:5173
cargo run -p mindmap_io --example sample -- out.svg     # render a sample map
```

The dev server runs the real Rust logic behind the real UI in any browser, so
most work needs no desktop toolchain.

## Build installers

Push to GitHub. `.github/workflows/ci.yml` runs the tests on Ubuntu, macOS and
Windows, then builds a `.dmg` (macOS) and `.msi` / `.exe` (Windows) and uploads
them as workflow artifacts. Builds are unsigned (personal use): on macOS
right click the app and choose Open the first time (xattr -cr /Applications/Mindloom.app); on Windows choose
"More info" then "Run anyway" in SmartScreen.


Local build, with Rust and Node installed:

```
npm install -g @tauri-apps/cli@2
tauri icon app-icon.png
tauri build
```

## Shortcuts

Tab add branch, Enter add sibling, C add a second central idea, F2 or double click edit, Delete remove, I add a picture as a node under the selected one, Shift+I place a free picture,
B label of the branch, Space fold, Ctrl or Cmd F search, Ctrl or Cmd Z / Y undo and redo, S save, O open, N new, 0 fit.
Drag a node to move it with its subtree. Shift plus drop on another node
re-parents it. Wheel zooms, dragging the background pans.

## Reorganising branches

The arrow keys move the selection. With Alt (Option on macOS), up and down change
the order of a branch among its siblings, left and right send a main branch to the
other side; dragging a main branch beyond the centre does the same.

Ctrl or Cmd with C, X, V and D copy, cut, paste and duplicate a whole branch, with
its formatting, pictures, formulas and inner links. It can be pasted in another
map or window; with nothing selected it becomes a new central idea. Other
programs receive an indented outline.

## Layout and branches

New maps are radial: the main branches go all around the central idea. The Map
style panel switches the map to two columns and back; older maps open
in columns, as they were.

Select a node and drag one of the two dots on its branch to bend it; a double
click on a dot gives the automatic curve back. The Branch panel draws a branch, with
everything under it, as organic, dotted or straight. Clean up removes all the
moves and bends made by hand, and keeps the order in which you see the branches.

## Labels of the branches

Select a node and press `B` (or Label in the Branch panel), or double click a branch, to
write a few words along it, up to 60 characters. Enter confirms, Esc cancels, an empty
text takes the label away. The words follow the curve, always from left to right, in the
font of the node and a little smaller. If they need more room the node moves further out;
on a branch made too short by hand they end with dots.

Labels are found by the search, saved in the `.mindloom` file and written in the SVG,
Markdown and OPML exports.

## Thickness of the branches

Branches, in the Map style panel, makes all the branches of the map thinner or thicker,
from 50% to 200% of the usual thickness. They keep their proportions, so main branches
stay the thickest. The map shows the result while the slider moves, and makes room for
thick branches. Each release is one undo step; a double click on the slider goes back to
100%. The thickness is saved in the `.mindloom` file and drawn in the SVG export.

## Themes

Theme, in the Map style panel, gives the whole map a set of colours with a background
that suits them: Classic, Meadow, Harbour, Paper, Dusk or Midnight. Branches, central
ideas and links change colour; a colour of your own stays, and so do fonts, sizes and
places. New branches take the colours of the theme. It is one undo step, and
background and pattern can still be changed afterwards.

The themes live in `crates/mindmap_core/src/theme.rs`.

## Background

In the Map style panel, Background gives the canvas a soft colour, light or dark, or
one of your choice; Auto goes back to the ground of Light or Dark. The text turns
dark or light to stay readable. Pattern adds faint dots, lines or squares. Both are
saved in the `.mindloom` file and drawn in the SVG export.

## Shadows

Shadows, in the Map style panel, puts a soft or a strong shadow under frames, pictures
and the backgrounds of texts, in the whole map. Branches and plain texts have none, and
nothing moves. The shade follows the background. The choice is saved in the `.mindloom`
file and drawn in the SVG export.

## Fills and icons

A node with a frame can be filled from the Shape panel: empty, a soft tint or the
full colour of the node. The text turns dark or light to stay readable.

Icon, in the Add menu, puts an icon beside the text, or above it, in three sizes. There
are 126, in groups, with a search by name. Without text the node is just the
icon. A node has either a picture or an icon.

The icons are Lucide 1.94.0 (ISC, with a part under MIT), unchanged, in
`ui/vendor/lucide` with their licence. To add one, put its `.svg` there and its
name in a group of `crates/mindmap_core/src/icons.rs`.

## Notes and web links

Note, in the Add menu, or `N`, opens a panel for the note of the
selected node: plain text, kept by itself when you close the panel or go to
another node. Web address, or `K`, gives the node a web or mail address.

A node shows a small sign for each, after its text. Rest the pointer on it to
read the note or the address, click it to open them. Addresses open in the
browser of the computer, only after a click, and only if they are http, https or
mailto. Both are in the SVG, Markdown and OPML exports, and OPML reads them back.

## Search

Ctrl or Cmd with F, or the Search button, opens a box at the top right. It finds
words in the texts of the nodes, in their notes, web addresses and branch labels, also
in folded branches, without minding capitals and accents. Enter and Shift+Enter
go from one result to the next; going to one in a folded branch opens it. Esc
closes the box.

## Pictures

A picture can be a node of the tree (Insert, "Image node", key I, or drop a file on a node) or
sit on the canvas on its own (Insert, "Free image", key Shift+I, or drop a file on empty canvas). Pasting an image from the clipboard asks which of the two you want (N node, F free image, Esc cancel). A node
can also take a picture on top of its text with "Image" in the Add menu, and the text then
becomes the caption. Drag a corner dot, or use the Size slider, to resize; the proportions are kept.
PNG, JPEG, GIF, WebP and SVG are accepted. Big bitmaps are scaled down to 1600 px on the longest side.
Pictures are stored once inside the `.mindloom` file (identical ones are shared, unused ones are dropped
on save) and are embedded in the SVG export.

## Known limits

* Quit in the macOS Dock and turning the computer off do not ask about unsaved
  changes. The recovery copy is offered at the next start.
* Labels are measured with the real glyph widths of the bundled fonts. Only
  characters those fonts lack (Greek, ideographs, emoji) are still estimated.
* The editor shows the LaTeX source at the size of the label, so long formulas
  wrap while they are being edited.
* The Tauri shell is written but has only been built in CI, not on the machine
  that authored it.
