# Annotate right on the screen with quick annotation

Quick annotation keeps a region capture exactly where it was on the screen, with a compact toolbar next to it. You add arrows, labels, or numbered steps and press **Enter**. The editor never opens, so you go from "I need a screenshot" to "pasted" in a few seconds.

Quick annotation is on by default. If region captures open in the editor instead, turn on **After choosing the region, annotate right there (Enter copies)** in [Preferences](customize.md#choose-what-happens-after-a-region-capture). It isn't used when a capture delay is set.

## Annotate a region capture

1. Press **Alt+Shift+S** and drag over an area.

   The capture stays in place, framed, with a toolbar below it (or above it, when there's no room below).

2. In the toolbar, select a tool: **Select**, **Arrow**, **Rectangle**, **Pen**, **Highlighter**, **Text**, **Step**, **Pixelate**, or **Blur**.
3. Pick a color and a width in the toolbar.
4. Draw on the capture.
5. Finish with one of these actions:

   | Action | Button | Shortcut |
   |---|---|---|
   | Copy the image and close | **Copy** | **Enter** or **Ctrl+C** |
   | Pin the image on top of the screen | **Pin** | **P** |
   | Save the image to a file | **Save** | **Ctrl+S** |
   | Continue in the full editor | **Editor** | **Ctrl+E** |
   | Cancel the capture | The close icon | **Esc** |

Every action except canceling also keeps the capture in the [library](library.md). If SnapKit was hidden before you started, copying hides it again.

> [!NOTE]
> While you're typing a text, **Enter** confirms the text and **Esc** cancels it. Press **Enter** again to copy the capture.

## Move or resize the capture

You can still change the captured area after you start annotating:

- **Move:** drag the border of the capture.
- **Resize:** drag a corner.

While you drag, the area shows the live screen with your annotations on top. When you release the mouse button, SnapKit takes a new shot of the new area and keeps your annotations editable. Moving takes the annotations along; resizing leaves them on the same spot of the screen.

## Need more tools?

Press **Ctrl+E** to continue in the full editor with everything you've drawn. There you have every tool, styles, zoom, and the **Image** menu.

Continue in the editor when you need to hide passwords, keys, or personal data. **Auto-redact** and filled rectangles are available only there. See [Hide passwords and personal data](hide-sensitive-data.md).

## Related

- [Tutorial: Take, annotate, and share your first screenshot](../tutorials/first-screenshot.md)
- [Keyboard shortcuts](../reference/keyboard-shortcuts.md#quick-annotation)
