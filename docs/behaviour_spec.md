# Behaviour spec (clean room)

Written from the reference screenshots, describing what a user can do and see,
in our own words. No third party code, icons, illustrations or fonts are used.
Visual identity (palette, frame artwork, icon, name) is original.

Approved exception (13 Dec 2026): open source libraries with a permissive
licence, including their fonts, may be used (first case: MathJax with mhchem).
Nothing is ever copied from Ayoa.

## Creating a map
1. Name the map, then choose the starting point (mind map first; task board and
   whiteboard are later phases).
2. Optional start modes: blank map, idea generation (AI, later), combine maps,
   import.
3. Pick a central idea frame. Frames are hand drawn marker outlines in several
   colours and shapes (box, speech bubble, cloud, filled variants), or a custom
   image.

## Canvas
* The central idea shows green plus handles at its left and right sides; they
  add branches. A "..." button opens a context menu: undo, redo, clean up,
  cut, copy, paste, copy branch link, select, add, format, export, delete, AI.
* A new branch starts as an empty editable box connected by a curved line.
* While editing text a format bar offers: font, size, bold, italic, underline,
  alignment, colour, background colour, shape, line style, add image, done.
* The add tool offers: box (with 12 frame shapes), branch (with 10 stroke
  styles such as tapered, dotted, arrow, dashed, wavy, zigzag), freehand, and
  auto inherit (new items copy the style of the previous one).
* Branches are organic: thick at the parent, tapering toward the tip, with
  control points to bend them by hand.
* Branches can carry a small task check mark and a label that follows the curve.

## Text background colour (implemented)
* The text of a node can have a coloured background, chosen in the format bar
  from a set of soft colours or freely, with a "none" option (the default).
* The background follows the size of the content (text and formulas), is kept
  while editing, saved in the `.mindloom` file and included in the SVG export.
* The text on it turns dark or light, whichever reads better.

## Text formatting (implemented)
* Bold, italic, underline and strikethrough apply to the selected words while
  editing, or to the whole text when the node is only selected.
* Each line of a text can be plain, a bulleted item or a numbered item. Items
  that follow each other share their left edge; numbers count by themselves and
  start again after any line that is not numbered. There is one level of list.
* While editing, Enter in a list starts the next item, and on an empty item it
  ends the list. Elsewhere Enter keeps adding a sibling, Shift+Enter a new line.
* Font and size can be chosen for the selected words while editing, or, with no
  selection, for what is typed next. With the node only selected, the font
  applies to the whole text, and a change of size changes every size by the same
  amount, so larger words stay larger. Sizes go from 8 to 80.
* A font or a size that covers the whole text becomes that of the node.
* Each line can be aligned to the left, centre (the default) or right, within
  the width of the text, or of the picture if the text is its caption. List
  items that follow each other with the same alignment move as a block.
* Keys: Ctrl or Cmd with B, I, U. Pasted text arrives without formatting.
* Formulas take the size of the text they are written in, and nothing else of
  its formatting.
* Saving a text with its formatting is one undo step. Maps saved before open
  unchanged.
* Export: everything in SVG; bold, italic, underline, strikethrough and lists in
  Markdown, without fonts, sizes and alignment; OPML keeps the plain text only.

## Images (implemented)
* A picture can be a node of the tree: it hangs on a branch like any node, can
  have children, and its text (if any) becomes a caption under the picture.
  Added with the "Image node" button or key I (child of the selected node),
  by pasting an image with a node selected, or by dropping a file on a node.
* A picture can also sit on the canvas on its own ("Free image", Shift+I, paste
  with nothing selected, or drop on empty canvas). It is not part of the tree:
  drag to move, Delete removes it.
* An existing node can take a picture with the "Image" button of the format bar.
* Resize by dragging a corner dot or with the Size slider; proportions are kept
  (24 to 2400 px wide). One drag or slider release is one undo step.
* Accepted: PNG, JPEG, GIF, WebP, SVG. Big bitmaps are scaled to 1600 px on the
  longest side. Pictures are stored once in the `.mindloom` file (identical ones
  shared, unused ones dropped on save) and embedded in the SVG export.

## Formulas (implemented)
Scope: mathematical formulas and chemical reactions. Structural molecule
drawings are out of scope.

* A node can hold a formula, also inline with text, stored as LaTeX source
  between `\(` and `\)`. A reaction is `\(\ce{...}\)`. A dollar sign is text.
* A formula alone on its line takes the large style, otherwise the inline one.
  It cannot span lines. Delimiters that are empty or never closed are text.
* A formula with an error is saved as typed and shows its source.
* Rendering: MathJax with the mhchem extension, SVG output, bundled locally.
* The editor shows a live preview and has two buttons: Formula and Reaction.
* Saving a label with its formulas is one undo step.
* Layout uses the measured size of the rendered formula, not the text estimate.
* The generated SVG is also stored in the `.mindloom` file, so the Rust export
  works without rendering again. Only plain drawings are accepted from a file;
  anything else is dropped and rendered again.
* Export: vector graphics in SVG, LaTeX source in Markdown and OPML.

## File safety (approved 16 Dec 2026, partly implemented)
Done so far: "Unsaved changes", and "Before losing a map" except closing the
desktop window. Until the rest is done, Save always asks where to save.

Goal: no action and no crash makes the user lose more than a few seconds of work
without having been asked.

Current file
* The app remembers which file the map came from. Save writes to that file
  without asking. A map that has no file yet asks where to save it.
* "Save as" (Ctrl or Cmd with Shift and S) always asks, and the chosen file
  becomes the current one. Exports never change the current file.
* A new map and an imported OPML outline have no file. An imported outline
  counts as unsaved from the start.
* The window title shows the file name, or "Untitled", with a mark in front
  when there are unsaved changes. A short message confirms each save.

Unsaved changes
* A map has unsaved changes when it differs from its last saved or opened state.
  Undoing back to that state makes it saved again, redoing makes it unsaved.
* Zoom, pan, selection and the typesetting of formulas are not changes. Anything
  that can be undone is, dark mode and folding included.
* Text still being typed counts: saving, or any of the actions below, first
  confirms it in the map.

Before losing a map
* New, Open, Import OPML and closing the window ask first if there are unsaved
  changes: Save, Don't save, Cancel. Enter means Save, Esc means Cancel.
* With Save, the action goes on only if the save succeeded. Cancelling the file
  dialog, or an error, cancels the action and leaves the map as it was.
* For Open and Import the question comes before choosing the file. A file that
  cannot be read leaves the current map untouched.

Safe writing
* A save never leaves a half written file: the new content is written completely
  next to the old one, then takes its place. If it fails, the old file is intact,
  the map stays unsaved and the error is shown.
* If the file was changed by something else since it was opened or last saved,
  Save asks: Overwrite, Save as, Cancel.

Recovery after a crash
* While there are unsaved changes, a recovery copy is kept in the app's own data
  folder, at most 5 seconds behind. The user's file is never written without an
  explicit save.
* The copy is removed after a save, or when the user chooses Don't save.
* If a copy is found at start, the app shows its name and time and offers
  Recover or Discard. A recovered map is unsaved and keeps its original file.
  Closing the question without choosing keeps the copy for the next start.
* Two windows of the app running together never touch each other's copy.
* A failure to write the copy shows one message and does not stop the work.

Recent files
* Next to Open, a list of the last 10 files opened or saved, newest first, with
  a command to clear it. A file that no longer exists is reported and leaves the
  list. The list stays on this computer.

In the browser (dev server)
* Only the unsaved changes mark, the questions for New, Open and Import, and the
  browser's own warning on leaving the page apply. Saving is a download.

Out of scope: version history, cloud copies, several maps open in one window,
opening a map by double clicking its file.

The `.mindloom` format does not change.

## Display options
View (mind map, task board, whiteboard), dyslexia mode, large controls, map
theme, auto layout, control points, auto focus (off, on, on plus), branch
thickness, branch label colour, shadows, background, dark mode, creators,
speed keys.

## Board options
Name, description, save as template, folder, archive, navigation settings,
duplicate, delete.

## Status in Mindloom
| Area | State |
| --- | --- |
| Central idea marker frame, organic tapered branches, underline labels | done |
| Add child and sibling, inline edit, drag, re-parent, collapse, undo and redo | done |
| Colour per main branch, shapes (text, box, cloud, marker), bold, italic, size | done |
| Links between nodes: solid or dashed, arrow at none, end, start or both ends, colour, follow nodes, drag to bend, drag ends to reattach, SVG export | done |
| Per node font choice (7 bundled fonts), shape picker with cloud, bubble, box, marker | done |
| Dark mode, auto layout, clean up, fit view, pan and zoom | done |
| Second and further central ideas: own tree, own colour, drag, link, delete, all exports | done |
| Save and open (.mindloom), export SVG, Markdown, OPML, import OPML | done |
| Images: as a node (with optional caption) or free on the canvas, resize, paste, drop, save, SVG export | done |
| Formulas and chemical reactions: inline or alone, live preview, save, all exports | done |
| Text background colour | done |
| Bold, italic, underline, strikethrough on single words, bulleted and numbered lists | done |
| Font and size on single words, alignment of single lines | done |
| File safety: unsaved changes mark, question before New, Open and Import | done |
| File safety: current file, question on closing the window, safe writing, recovery, recent files | next |
| Branch styles beyond tapered, dotted, straight; control points | next |
| Notes, task check marks, branch labels | next |
| Themes, branch thickness slider, shadows, background, auto focus | next |
| PNG and PDF export, templates, folders | later |
| Task board, whiteboard, AI ideas, collaboration | not planned for now |
