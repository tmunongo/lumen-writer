# Writing in Lumen

## App identity

Lumen’s mark is a folded ivory page in the shape of an L, with an amber-lit edge on a midnight-teal tile. Use it on the welcome screen, in Finder and in the Dock. The editor follows the writer’s system appearance and accent. The book face belongs to read-through and the welcome wordmark.

The built-in image generator produced the master with this prompt:

> A single finished 1024×1024 macOS app icon for Lumen, a nonfiction manuscript editor. A deep midnight-teal rounded-square tile with one bold sculptural ivory sheet folded into a capital L. The lower fold turns upward and catches warm amber light. Tactile paper edges, restrained depth, broad clean silhouette legible in the Dock at 16 pixels. Frontal view, centered tile occupying about 86 percent of the square, generous transparent margin outside it. No wordmark, no lettering beyond the implied L, no small decoration or background scene.

The insertion point is the center of the workspace. Open on the last sheet and sentence. Use the macOS system typeface, accent, toolbar, split view and inspector. Center an adjustable column of prose with breathing room above the first line. Focus collapses the sidebars and count. Restore exactly where the writer left off.

A chapter is directly writable. Its optional sheets appear beneath it in manuscript order. The research margin follows the active chapter. Show the excerpt first, then the writer's reason for keeping it, then its origin. Insert a source note at the caret and make the return journey from that note to its excerpt possible.

Use genuine manuscript text for design review. Inspect a narrow and a wide window, both appearances, a long citation, and an empty chapter. Check typing, saving and relaunching as well as appearance.

## Native workspace review

An independent oil-ui review scored the light, dark and Focus layouts 8/10. The review identified low contrast in the selected chapter and a divider that drew attention away from the manuscript. The final treatment uses explicit selection colors in both appearances, a quieter divider and matching numbers beside a source and its citation. The native editor checks cover switching into and out of Focus at the same caret position. VoiceOver and system dictation still need hands-on checks.

## Read-through

Follow a chapter from its running manuscript title to the chapter heading and prose. Use a serif reading face and the system typeface for controls. Amber marks identify private revision notes. Each mark has a native margin button that opens its note without breaking the reading column. The sources pane groups citations and unused research by chapter. An independent oil-ui visual review scored the reader 8/10 before the final heading and margin refinements.

## Desktop project flow

- At 1080 × 740 a writer can choose a project, give it a name and start a first draft in one window.
- Keep Book, Blog Post and YouTube Script visible together. Give Create Project the strongest contrast and leave opening an existing folder within reach.
- Use the two panes of the [IntelliJ wizard](https://www.jetbrains.com/help/idea/new-project-wizard.html). Each choice changes the outline prompts to match the writing task.
- Let the translucent sidebar flow into the title bar above the solid writing surface. Use the [VS Code title bar](https://code.visualstudio.com/docs/getstarted/userinterface) as a reference for centering project search.
- Use regular and semibold system text, Lumen's teal for selection, a bright glass edge and the bundled line icons. Keep the existing amber comment marks.
- Update selection immediately without moving the form. Show creation errors inline, keep the entered values and put the caret in the first draft on success.

### Window material

Follow the [native sidebar approach](https://github.com/sxhxliang/gpui-liquid-glass). GPUI 0.3 already supports embedding AppKit views beneath its Metal surface. Use one `NSGlassEffectView` on macOS 26+ and `NSVisualEffectView` on older macOS. The material spans the window. GPUI draws the controls over it and handles mouse input. The opaque editor or wizard covers the material below the title bar and to the right of the sidebar. Round the inside corner where they meet. Other platforms and offscreen previews use a solid theme surface. Follow the system appearance for foreground colors without applying a tint over the glass. Use opaque charcoal (`#25272A`) for the dark editor.

For a live check, move the window between contrasting backgrounds. The sidebar and title bar should respond together while the paper stays solid. Resize it, click a project type, scroll a long outline and enter and exit Focus. Check light and dark appearances and Reduce Transparency. A headless render cannot verify desktop sampling.
