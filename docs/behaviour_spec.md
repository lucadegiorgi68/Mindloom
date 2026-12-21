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
* When the size of the window changes, the central idea goes to the middle of the
  window, without changing zoom. With several central ideas it is the one nearest
  to the middle. A text being edited stays in sight. It is not a change to the map.
* Branches can carry a small task check mark (later) and a label that follows the
  curve (see below).

## Automatic fit (experimental)

* Auto fit is on by default and can be switched off beside Fit. The choice lasts
  for the current app session.
* After an edit changes the map bounds, if the map extends beyond the visible
  canvas, the view zooms out and moves just enough to fit it with a margin.
  Removing content never automatically zooms in.
* Typing and dragging keep their current view until the gesture is complete.
  Manual zoom and pan remain available. Fit still fits the whole map on request.
* The view does not change the document, undo history, saved file or exports.

## Text background colour (implemented)
* The text of a node can have a coloured background, chosen in the Text panel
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
* An existing node can take a picture with "Image" in the Add menu.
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

## File safety (implemented)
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
* On macOS, Cmd+Q and Quit in the app menu ask like closing the window. Quit in
  the Dock and turning the computer off, on any system, do not: the recovery copy
  is kept and offered at the next start.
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
* Text still being typed is in the copy too.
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

## Reorganising branches (implemented)
Goal: rearranging a map that already exists is as quick as adding to it.

A branch here is a node with everything under it, folded nodes included. A main
branch hangs directly on a central idea. Every action below that changes the map
is one undo step.

Moving with the arrow keys
* With a node selected, the arrow away from the central idea selects the child
  nearest in height, the arrow towards it selects the parent. From a central
  idea, left and right select the nearest main branch on that side.
* Up and down select the next node above or below at the same level, on the same
  side of the same tree, also across different parents. From a central idea they
  go to the previous or next central idea.
* With no node in that direction the selection stays. A folded branch is not
  opened.
* With nothing selected, any arrow selects the first central idea.
* The view pans just enough to show the selected node, without changing zoom.
* While editing, arrows move in the text as they do now. Selection is not a
  change to the map.

Order of siblings
* Alt (Option on macOS) with up or down swaps the selected branch with the
  sibling above or below. Main branches swap only with those on the same side.
  At the end of the list nothing happens.
* A branch moved this way returns to its automatic place, so the new order is
  visible. Moves by hand inside it, and those of its siblings, are kept.
* The order is also that of the Markdown and OPML exports.

Side of a main branch
* Dragging a main branch and dropping it with its centre beyond the centre of its
  central idea moves it to that side, with everything under it. It stays where it
  was dropped, and takes its place in the order of that side by height.
* Alt with left or right does the same from the keyboard: the branch goes to its
  automatic place, last on the new side. Towards the side it is already on,
  nothing happens.
* Moves by hand inside the branch are mirrored. Colour, text and links stay.
* Other branches have no side of their own: dragging them only moves them, as
  now, and Alt with left or right does nothing. Shift and drop still re-parents.

Copy, cut, paste and duplicate
* Ctrl or Cmd with C copies the selected branch, X cuts it, V pastes it, D
  duplicates it.
* A copy holds texts with their formatting and formulas, shapes, backgrounds,
  pictures, folding, moves by hand inside the branch, and the links with both
  ends in the branch. Links to the rest of the map are left out.
* Paste adds the branch as the last child of the selected node, opening it if
  it is folded. Colours follow the same rule as re-parenting: the branch takes
  the colour of its new home, or the next palette colour as a main branch.
* With nothing selected, the pasted branch becomes a new central idea.
* Duplicate puts the copy right after the original, on the same side and with the
  same colours, and leaves the clipboard alone. A duplicated central idea is a
  new central idea.
* The new branch is selected. The same copy can be pasted many times, also after
  opening another map or in another Mindloom window.
* The first central idea can be copied but not cut, as it cannot be deleted.
  Cutting removes the branch only once the copy has succeeded.
* In other programs the copy pastes as plain text, one node per line, indented
  by level.
* Pasting a picture keeps asking "Node" or "Free image". The clipboard holds one
  thing, so the latest copy wins. While editing, these keys act on the text.
* What arrives from the clipboard is checked like a file: formula drawings that
  are not plain are dropped and rendered again, and unreadable content changes
  nothing and shows a message.

Out of scope: selecting several branches at once, copying links or free pictures
on their own, turning text copied from other programs into branches, dropping a
branch between two siblings with the mouse.

The `.mindloom` format does not change.

## Radial layout and branch shape (implemented)
Goal: a map grows all around its central idea, and each branch can be given the
curve and the line the user wants.

Radial layout
* A map has one of two layouts, chosen in the Map style panel: Radial or
  Columns, which is the layout used so far. It holds for every central idea of
  the map.
* New maps and imported outlines start as Radial. Maps saved before open in
  Columns and look exactly as they did.
* In Radial the main branches spread around the central idea, also above and
  below it. Each still belongs to the left or the right side, and its order on
  that side goes from top to bottom.
* On each side the main branches follow an arc: the middle ones sit further out,
  the first and the last closer to the centre line. With one branch on a side it
  sits level with the central idea.
* A main branch leaves the frame at the point that faces its label, so the high
  ones start from the top edge and the low ones from the bottom edge. It reaches
  the label horizontally, as now.
* From the main branches outwards nothing changes: children grow away from the
  centre, and every text stays horizontal on its underline.
* Without moves by hand, nodes never overlap and main branches never cross each
  other, whatever the size of texts and pictures. Trees of different central
  ideas keep their distance.
* The layout is automatic: adding, folding or deleting makes room or closes it.
  The same map always gives the same drawing.
* Arrow keys, order, change of side and dragging work as in Columns.
* Changing layout is one undo step. Moves by hand are kept, measured from the new
  automatic places; Clean up removes them.

Clean up
* Clean up removes all the moves and bends made by hand, but keeps the order in
  which the branches are seen: at every level, siblings on the same side are put
  in order from top to bottom as they are on the canvas, then go to their
  automatic places. It is one undo step.
* Without moves by hand the order does not change. Branches hidden by a fold keep
  the order they had. Sides and the order of the central ideas do not change.

Control points
* With a node selected, the branch that reaches it shows two dots, one near its
  start and one near its end. Dragging a dot bends the branch; the two ends and
  the underline stay where they are. One drag is one undo step.
* A central idea has no dots, because no branch reaches it.
* The bend is relative to the two ends: it follows the nodes when they move, and
  is mirrored when the branch changes side. A dot cannot go further from the
  branch than one and a half times its length.
* A double click on either dot gives the branch its automatic curve back. Clean
  up does it for the whole map, together with the moves by hand.
* Copies and duplicates keep the bends inside the branch. Re-parenting and
  pasting give the branch that is moved its automatic curve.

Branch style
* With a node selected, the Branch panel offers three lines for its branch:
  Organic (thick to thin, the default), Dotted and Straight.
* The choice holds for the branch and everything under it, so a whole part of the
  map changes at once; a smaller part can then be changed again. On a central
  idea it holds for its whole tree. It is one undo step.
* New nodes take the style of their parent. Re-parented and pasted branches keep
  their own.
* Straight is a real straight line up to the label, still thinner at the tip. It
  has no dots; a bend given before comes back with another style.

Saving and export
* Layout, bends and styles are saved in the `.mindloom` file as additions: older
  files open as before. An older version of the app can still open a new file,
  but ignores the layout and the bends, and loses them if it saves.
* All of it is in the SVG export. Markdown and OPML do not change.

Out of scope: nodes with a rotated text, more than two dots per
branch, other lines (dashed, wavy, zigzag, arrows), thickness chosen by hand, a
different layout for each central idea.

## Filled shapes and icons (implemented)
Goal: the important parts of a map stand out at a glance, by colour and by sign.

Filled shapes
* A node with a frame (box, cloud, speech bubble or marker) can be filled in one
  of three ways, chosen in the Shape panel: None (the default), Soft or Solid.
  Central ideas too.
* Solid uses the colour of the node. Soft is a light tint of it, mixed with the
  colour of the canvas, so it also suits dark mode. Both follow the colour of the
  branch when it changes.
* The frame is still drawn around the fill, with its hand drawn look.
* The text, its formulas and its icon turn dark or light on a fill, whichever
  reads better. A background colour given to the text stays, on top of the fill.
* With a picture, the fill shows around it and behind the caption.
* A node without a frame cannot be filled, and the choice is disabled. A fill
  given before comes back when the node gets a frame again.
* The fill is of that node only: children and siblings do not take it. Choosing
  it is one undo step.

Icons
* A node can have one icon, chosen with Icon in the Add menu. It
  opens a panel with the icons in groups (for example study, work, time, people,
  places, health, signs), a search box for their English names, and "None".
* The icon sits to the left of the text, centred on its height, or above it. It
  has three sizes, Small, Medium (the default) and Large, which follow the size of
  the text of the node. Place and size are in the same panel.
* Icons are line drawings in the colour of the branch. On a Solid or Soft fill
  they take the colour of the text.
* The icon is part of the node: it moves, folds and is copied with it, makes room
  in the layout, and the underline runs below it too. It stays visible while the
  text is being edited.
* A node can be just an icon, without text.
* A node has either a picture or an icon. With a picture the Icon button is
  disabled; giving a picture to a node with an icon replaces the icon.
* New nodes start without an icon. Choosing, changing or removing an icon, its
  place or its size is one undo step each.

Where the icons come from
* About 120 icons chosen from Lucide (ISC licence, with a part under MIT), from
  one fixed version, bundled in the app without changes and with the text of both
  licences. Nothing is downloaded while the app runs.
* The groups and the choice of icons are ours.

Saving and export
* The `.mindloom` file holds the fill and the name, place and size of the icon,
  not its drawing. Older files open as before. An older version of the app opens
  a new file without fills and icons, and loses them if it saves.
* An icon with a name the app does not know, from a newer version or a damaged
  file, shows as an empty dashed square and its name is kept when saving.
* SVG export draws fills and icons as vectors. Markdown and OPML leave them out,
  except that in Markdown, and in the plain text of a copied branch, a node with
  only an icon shows the icon's name in brackets.

Out of scope: a fill of another colour than the node's, gradients, shadows,
patterns, several icons on one node, coloured or emoji icons, icons drawn or
imported by the user (a picture does that), icons free on the canvas.

## Notes and web links (implemented)
Goal: details and sources stay with the node they belong to, without filling the
drawing.

Notes
* Every node, central ideas included, can have one note: plain text on as many
  lines as needed, up to 20,000 characters.
* Note in the Add menu, or key N, opens the note of the selected
  node in a panel on the right side of the window. The map stays visible and can
  be used meanwhile.
* With the panel open, selecting another node shows the note of that node. With
  nothing selected the panel says so and cannot be written in.
* What is written is kept without a button to confirm: when the panel is closed
  (Esc or its close button), when another node is selected, and before any other
  command. Each time is one undo step, and none if the text is the same.
* Text still being typed counts as an unsaved change: it is included in a save
  and in the recovery copy, like that of a label.
* An empty note, or one of only blanks, is no note.

Web links
* Every node can have one web address, given with Web address in the
  Add menu or key K. A small panel has a box for the address and the buttons Open and
  Remove. Enter confirms, Esc leaves the address as it was.
* Accepted: addresses that start with http, https or mailto, up to 2,000
  characters. One written without a beginning, such as example.org, gets https,
  and a mail address such as name@example.org gets mailto. Anything else
  is refused with a message and nothing changes.
* Giving, changing or removing the address is one undo step each.

Signs on the node
* A node with a note shows a small note sign, one with an address a small link
  sign, to the right of the text and centred on its height; the note comes first.
  With a picture they are to the right of the caption, or under the picture if
  there is no caption.
* They take the colour of the icon of the node, or the one it would have, and
  follow the size of the text. They make room in the layout, and the underline
  runs below them too. They stay visible while the text is being edited.
* Resting the pointer on a sign shows the beginning of the note, or the whole
  address. A click on the note sign selects the node and opens the panel. A click
  on the link sign opens the address. A drag that starts on a sign moves the node.

Opening an address
* An address opens in the default browser, or mail program, of the computer, never
  inside Mindloom, and only after a click of the user on the sign or on Open.
* The kind of address is checked again at that moment. One of another kind, from a
  damaged or foreign file, is kept as it is but is never opened: a message
  says so.
* Mindloom never contacts the address itself: no previews, titles or site icons.

Copies, saving and export
* Copy, cut, paste and duplicate keep notes and addresses. New nodes have none.
* Both are saved in the `.mindloom` file as additions. Older files open as before.
  An older version of the app opens a new file without them, and loses them if it
  saves.
* SVG: the signs are drawn. The link sign is a real link, if the address is of an
  accepted kind, and the note sign shows the note when the pointer rests on it.
* Markdown: the text of the node becomes a link, and the note follows it, indented
  as a quotation.
* OPML: the note and the address are written as attributes that other outliners
  know (`_note` and `url`), and are read back on import. Line breaks are kept.
* The plain text of a copied branch leaves both out.

New dependency
* The desktop app needs the official Tauri plugin that opens addresses (`opener`,
  MIT or Apache 2.0), limited to the three accepted kinds. In the dev server the
  browser opens a new tab.

Out of scope: formatting, pictures and formulas in a note, several addresses on
one node, addresses in the middle of a text, links to files on the computer or to
other maps.

## Search (implemented)
Goal: in a large map, any word can be found in a moment, also when it is hidden
in a note or in a folded branch.

Opening and typing
* Ctrl or Cmd with F, or the Search button of the toolbar, opens a search box at
  the top of the window, with the number of results and the buttons Previous,
  Next and Close. While editing a label or a note, the text is confirmed first.
* The search starts while typing. An empty box finds nothing.
* Capitals and accents do not count: "citta" finds "Città", "CITTÀ" and
  "città". The words are found anywhere, also inside other words. Blanks count
  as one.

Where it looks
* In the text of every node, captions included, with formulas as they are
  written (the LaTeX source). In the note and in the web address of every node, and
  in the label of its branch.
* In every tree of the map, folded branches included.
* Not in icon names, pictures, links between nodes or the names of colours.

Results
* Each node is one result, wherever the words are found in it. Results follow
  the order of the map: central ideas in their order, and in each tree a node
  comes before its children, as in the outline export.
* The box shows "3 of 12", or "No results". After the last result Next goes back
  to the first.
* Enter or Next goes to the next result, Shift+Enter or Previous to the one
  before. The first one is chosen at once while typing, starting from the
  selected node.
* Every node with a result has a clear ring around it; the current one is also
  selected. The view pans just enough to show it, without changing zoom.
* When the words are only in the note, the note sign of the node is ringed and
  the note panel, if it is open, shows the note with the words marked. When they
  are only in the address, the link sign is ringed; only in the label of the branch,
  the label.
* A result inside a folded branch is counted. Going to it opens the folds above
  it: this changes the map and is one undo step, as folding by hand.
* Results follow the map: adding, changing or deleting text while the box is open
  updates them, and the current result stays if it still is one.

Closing
* Esc or Close closes the box and removes the rings. The current result stays
  selected. Opening the box again shows the last words, all selected.
* The box remembers nothing between maps or between starts of the app.

What does not change
* Searching is not a change to the map, except for the opened folds. Nothing of it
  is saved in the `.mindloom` file or in the exports.
* With the box open, the map can still be used: keys typed in the box stay in it,
  except those of the files.

Out of scope: replacing text, whole words only, matching capitals, regular
expressions, searching in several maps or files, showing only the results and
hiding the rest of the map.

The `.mindloom` format does not change.

## Width of the text (implemented)
Goal: a long text can be made narrower and taller, so it reads as a block and
does not stretch the map sideways.

The handle
* With a node selected, a small handle shows at the middle of the edge of its
  text, on the side away from its branch: on the right for nodes of the right
  side, on the left for those of the left side. A central idea has two, one per
  side, and its text narrows from both. The end of the branch stays where it is.
* Dragging the handle towards the text makes it narrower: the lines break
  between words and the node grows taller. Dragging it back makes it wider, up
  to the width of the longest line, and no further.
* It can go down to a column of single characters, or to the width of the widest
  formula.
* A text that cannot be made narrower, such as a single character, has no handle.
* When the edge of the text is out of the window, the handle waits at the edge
  of the window, so a long text can always be reached.
* While dragging, the map shows the result. One drag is one undo step.
* A double click on the handle gives the text its automatic width back.
* Nodes with a picture and nodes without text have no handle.

A largest width, not a fixed one
* The width chosen is a limit: a shorter text stays as narrow as it is, and one
  that grows longer breaks by itself. Each line chosen by hand with Shift+Enter
  still begins a line.
* The limit follows the size of the text: with A+ and A- the block keeps its
  shape.
* Lines break between words. Only a word wider than the limit is broken inside,
  as in the editor. A formula always stays whole.
* In a list, the following lines of an item start where its text starts, not
  under the bullet or the number.
* Each line made this way is aligned like the line it comes from.
* Frame, fill, background of the text, icon, signs and underline follow the
  block, and the layout makes room.

Saving and export
* The limit is saved in the `.mindloom` file as an addition. Older files open as
  before; an older version of the app ignores the limit, and loses it if it
  saves.
* Copy, cut, paste and duplicate keep it. New nodes have none.
* SVG draws the lines as they are on screen. Markdown, OPML, search and the
  plain text of a copied branch do not change: the breaks are only drawn.

Out of scope: the width of a caption under a picture, a handle while the text is
being edited, breaking words with hyphens, a width chosen for many nodes at
once.

## Size of all the text (implemented)
Goal: one command gives every text of the map the same size, from the start of a
map or at any later moment.

The command
* The Map style panel has "Text size", with A-, a number and A+. It acts on the whole map,
  whatever is selected. Each press changes the number by 2, or less at the limit.
* The number goes from 8 to 80. At the limit the button that can go no further is
  disabled.
* New maps start at 20, with a central idea one and a half times as large until
  the command is used.

What changes
* Every text takes exactly the size of the number: nodes, central ideas, captions,
  words with a size of their own, also in folded branches. Differences of size
  are lost; the rest of the formatting stays.
* Formulas, icons, signs and the width chosen with the handle follow the text.
  Pictures do not change, and moves by hand are kept.
* Nodes added later get the size of the map, and new central ideas that of the
  first one. Pasted branches
  keep the sizes they were copied with.
* Each press is one undo step.

With the other commands on size
* A- and A+ of the format bar and the size of the selected words work as before,
  on that text only, and do not change the number. A size given this way holds
  until the next use of the command, which makes all the texts equal again.

Saving
* The number is saved in the `.mindloom` file as an addition. Older files open as
  before, with 20. An older version of the app shows the right sizes, but loses
  the number if it saves.
* Exports show the sizes as they are on screen.

Out of scope: one font for the whole map, a size remembered for the next maps,
typing the number.

## Menus (implemented)
Goal: the commands used all the time stay in sight, the others are found by
subject, and there is room for new ones.

The toolbar
* In sight: Save, Undo, Redo, Add branch, Link, Clean up, Fit and Search.
* The File menu has New, Open, Save as, Import, the exports and the recent files.
* The Insert menu has what can be added besides a branch: a sibling, a central
  idea, an image node and a free image.
* The Map style panel has what changes the look of the whole map: theme, layout, size of
  all the text, thickness of the branches, shadows, light or dark, background and
  pattern.

The format bar, for the selected node
* In sight: font, A-, A+, bold, italic, Fold and Delete. Fold reads Unfold on a
  folded node, and is disabled on a node without children. Delete is disabled on
  the first central idea.
* The Text panel has underline, strikethrough, lists, alignment and background.
* The Shape panel has the frame and its fill.
* The Branch panel has the colour, the line and the label of the branch. Its button shows the
  colour of the node.
* The Add menu has image, icon, note and web address.

How they behave
* A menu closes after a choice, with a press elsewhere, or with Esc. It shows the
  keys of its commands.
* A panel stays open while the map is used, so its choices can be tried. It closes
  with its button or with Esc. Those of the format bar also stay when another node
  is selected, and close when none is, or when a text is edited.
* Each bar has one menu or panel open at a time.
* F10 goes to the toolbar, and pressed again to the format bar. Left and right move
  along a bar, down opens a menu, the arrows move inside it, Enter chooses, and Esc
  goes back.
* The other keys do not change. Opening menus is not a change to the map.

Out of scope: menus of the operating system, a menu with the right button of the
mouse, bars arranged by the user.

The `.mindloom` format does not change.

## Background of the canvas (implemented)
Goal: a map can have a ground of its own, without losing legibility.

Colour
* The Map style panel has "Background": Auto, some soft colours, light and dark,
  and a free one. Auto, the default, is the ground of Light or Dark.
* A chosen colour holds in Light and in Dark, which then change only the bars and
  the panels.
* The text with nothing behind it turns dark or light, whichever reads better on
  the colour. Soft fills are mixed with it. The colours of branches, links and
  frames do not change.

Pattern
* "Pattern" offers None (the default), Dots, Lines or Squares, with any colour.
* It is faint, in a shade of the ground. It moves and grows with the map; from afar
  its squares get larger, so that it stays light.
* It is only a drawing: nodes do not snap to it.

Saving and export
* Colour and pattern hold for the whole map and are one undo step each.
* They are saved in the `.mindloom` file as additions. Older files open as before;
  an older version of the app ignores them, and loses them if it saves.
* Both are in the SVG export. Markdown and OPML do not change.

Out of scope: pictures as a background, gradients, the size and the colour of the
pattern chosen by hand, a background remembered for the next maps.

## Themes of the map (implemented)
Goal: one choice gives the whole map colours that go well together, without
touching what was made by hand.

The themes
* A theme is a set of eight colours for the branches, one for the first central
  idea and five for the others, with a background and a pattern.
* The Map style panel shows them under "Theme", each with a small preview. There are
  six, with palettes of our own: Classic (the colours used so far, automatic
  background), Meadow, Harbour and Paper, which are light, Dusk and Midnight, which
  are dark. Paper has lines and Midnight has dots.

Choosing one
* Every colour of the current theme becomes the one with the same place in the new
  theme: branches, central ideas and links. Any other colour stays as it is.
* Background and pattern become those of the theme, and Light or Dark follows the
  background. Classic has the automatic background, so it keeps Light or Dark as it
  is. All of them can then be changed by hand without leaving the theme; choosing the
  same theme again gives them back.
* Fills, icons and the colour of the text follow, as they do for any colour.
* Fonts, sizes, shapes, lines, places and the background of the texts do not change.
* It is one undo step.

Afterwards
* New, re-parented and pasted branches, and new central ideas, take the colours of
  the theme. A branch copied with another theme changes its colours in the same way.
* The colours offered for branches and links are those of the theme.

Saving and export
* The name of the theme is saved in the `.mindloom` file as an addition. Older files
  open as before, as Classic. An older version of the app shows the right colours, but
  loses the name if it saves.
* A theme the app does not know, from a newer version, keeps its colours and its name;
  what is added takes the colours of Classic.
* The SVG export shows it all. Markdown and OPML do not change.

Out of scope: themes made by the user, fonts that come with a theme, a theme
remembered for the next maps, thickness of the branches, shadows.

## Thickness of the branches (implemented)
Goal: the branches of a map can be lighter or bolder, without losing the difference
between the main ones and the others.

The command
* The Map style panel has "Branches", a slider from 50% to 200% in steps of 10, with
  its number. The usual thickness is 100%. It acts on the whole map, whatever is
  selected, and holds for the branches added later too.
* The map shows the result while the slider moves. Each release is one undo step, and
  none if the thickness is the same. With the slider chosen from the keyboard, the left
  and right arrows move it, one undo step each.
* A double click on the slider gives 100% back.

What changes
* Every level changes in proportion: main branches stay the thickest, and each branch
  still gets thinner towards its tip. It holds for the three lines, Organic, Dotted and
  Straight, and for the underline below the text.
* Above 100% the layout makes room, so that the underline does not touch the text or
  the nodes nearby. Below 100% nothing moves.
* Frames, links, texts, bends and moves by hand do not change. A theme does not change
  the thickness.

Saving and export
* The thickness is saved in the `.mindloom` file as an addition. Older files open as
  before, at 100%. An older version of the app ignores it, and loses it if it saves.
* Pasted branches take the thickness of the map they arrive in.
* The SVG export shows it. Markdown and OPML do not change.

Out of scope: a thickness for one branch alone, start and tip chosen apart, a thickness
remembered for the next maps.

## Shadows (implemented)
Goal: frames and pictures can stand out from the canvas, without dirtying the organic
drawing.

The command
* The Map style panel has "Shadows": None (the default), Soft and Strong. It holds for
  the whole map, also for what is added later. Each choice is one undo step.

What casts a shadow
* Nodes with a frame, central ideas included. The shadow follows the hand drawn shape,
  and with an empty frame it shows only outside.
* Pictures, free or on a node without a frame, and the background colour of a text
  without a frame. With a frame, only the frame casts one.
* Branches, links, plain texts, icons and formulas cast none.

How it looks
* It is blurred and falls a little below, always in the same direction. Its colour is a
  dark shade of the ground, stronger on dark grounds.
* Nothing moves: the layout is the same with and without shadows.
* A theme does not change the choice, but the colour follows the new background.

Saving and export
* The choice is saved in the `.mindloom` file as an addition. Older files open as
  before, without shadows. An older version of the app ignores it, and loses it if it
  saves.
* The SVG export shows them. Markdown and OPML do not change.

Out of scope: a shadow for one node alone, colour, direction and blur chosen by hand,
shadows under the branches.

## Labels of the branches (implemented)
Goal: a branch can say how its two nodes are related ("because", "for example").

Writing one
* Every branch can have one label: a single line of up to 60 characters. A central
  idea has none, because no branch reaches it.
* With a node selected, Label in the Branch panel or key B opens a small box on the
  branch that reaches it. A double click on a branch, or on its label, does the same.
* Enter, or a press elsewhere, confirms; Esc leaves the label as it was. An empty text
  takes it away. Each time is one undo step, and none if the text is the same.
* Text still being typed counts as an unsaved change: it is included in a save and in
  the recovery copy.

How it looks
* The text follows the curve, just above the branch, in the middle of its length or as
  near to it as there is room. It always reads from left to right.
* It has the font of the node, at 70% of the size of its text and never below 8,
  without bold or italic. Its colour is that of a text with nothing behind it.
* On a very sharp bend made by hand it follows a softer line, so that its letters do not
  run into each other.

Making room
* If the label needs more than the branch has, the node moves further out, as much as
  needed, with everything under it. The added stretch is level, also for a straight
  branch. The other branches stay where they are.
* Without moves by hand, a label is always whole, and covers no node, no other branch
  and no other label, in both layouts.
* On a branch made too short by hand the text ends with dots; the whole of it is kept.

Copies, saving and export
* Copy, cut, paste, duplicate and a change of parent keep it. A branch pasted as a
  central idea loses its own. New nodes have none.
* It is saved in the `.mindloom` file as an addition. Older files open as before; an older
  version of the app ignores it, and loses it if it saves.
* SVG: real text along the curve. Markdown: in italics and round brackets, before the text
  of the node. OPML: the attribute `_label`, read back on import. The plain text of a
  copied branch leaves it out.

Out of scope: formulas and formatting in a label, more lines, a colour or a place chosen
by hand, labels on the links between nodes.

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
| File safety: current file, unsaved changes, safe writing, recovery after a crash, recent files | done |
| Reorganising branches: arrow keys, order of siblings, change of side, copy, cut, paste, duplicate | done |
| Radial layout, control points, choice between organic, dotted and straight branches | done |
| Filled shapes, icons beside the text | done |
| Other branch styles: dashed, wavy, zigzag, arrow | later |
| Notes and web links on nodes | done |
| Search in texts, notes and addresses | done |
| Width of the text chosen with a handle, lines that break by themselves | done |
| Size of all the text, with one command | done |
| Menus and panels by subject in the toolbar and the format bar | done |
| Background of the canvas: colour and pattern | done |
| Themes: colours of branches and central ideas with their background | done |
| Thickness of all the branches, with a slider | done |
| Shadows of frames, pictures and text backgrounds | done |
| Labels that follow the branches | done |
| Task check marks | next |
| Auto focus | next |
| PNG and PDF export, templates, folders | later |
| Task board, whiteboard, AI ideas, collaboration | not planned for now |
