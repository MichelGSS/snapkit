# Capture modes

All capture buttons are on the left side of the SnapKit top bar. When the window is narrow, the bar wraps to more rows.

| Button | What it captures | Selection | Result opens in |
|---|---|---|---|
| **Region** | An area you drag, or the window you select | Live overlay on all monitors | Quick annotation. You can [choose another result](preferences.md#after-choosing-the-region). With a delay, the editor. |
| **Repeat** | The area of your last region capture, in the same place. Available after the first one. | None | The same as **Region** |
| **Full screen** | The monitor the pointer is on | None | Editor |
| **All screens** | Every monitor in one image. Shown only with two or more monitors. | None | Editor |
| **Scrolling** | A scrolling area, from start to end, scrolled automatically | Window or dragged area | Editor |
| **Panoramic** | An area you scroll by hand, in any direction | Window or dragged area | Editor |
| **Video** | An area recorded as MP4 with sound | Window or dragged area | Video editor |
| **GIF** | An area recorded straight to an animated GIF, without sound | Window or dragged area | Editor, showing the first frame. The GIF is in the library. |
| **Step by step** | A shot of an area at every click and **Enter** | Window or dragged area | Editor, as one stacked guide |

## Selection overlay

When a mode needs a selection, SnapKit shows a transparent overlay over all monitors. On Windows and macOS, the screen stays live underneath. On Linux, you select on a picture of the desktop.

| Element | Description |
|---|---|
| Window outline | The window under the pointer, with its size in pixels. Select it to capture the whole window. |
| Part outline | On Windows, a panel, a button, or another part of the window. Turn the mouse wheel forward for a smaller part and back for a larger one, up to the whole window. |
| Magnifier | An enlarged view of the pixels around the pointer, for precise edges. |
| Scrolling arrows | In **Region** mode, over windows larger than about 180 × 140 points: vertical, horizontal, and both-ways scrolling capture. |
| Size label | The size of the current selection, in pixels. |
| Confirmation bar | For an adjustable region: **Capture (Enter)**, **Redo**, and a close icon. |

### Adjustable region

In **Scrolling**, **Panoramic**, **Video**, **GIF**, and **Step by step** modes, and in **Region** mode with **Adjust the area first (opens in the editor)** or with a delay, a dragged area isn't captured immediately:

- Drag the middle of the area to move it.
- Drag one of the eight handles to resize it.
- Press the arrow keys to move it 1 pixel at a time, or 10 pixels with **Shift**.
- Confirm with **Enter**, **Ctrl+C**, a double-click inside the area, or **Capture (Enter)**.
- Select **Redo** to draw the area again, or press **Esc** to cancel.

With **Capture right away (copies immediately)**, there is no adjustment, even with a delay.

## Options menu

| Option | Values | Default |
|---|---|---|
| **Wait before capturing** | **No delay**, **Delay 3 s**, **Delay 5 s**, **Delay 10 s** | No delay |
| **Include the mouse cursor** | On or off | Off |

The **Options** button shows the active options, for example **Options: Delay 5 s, with cursor**.

## Limits

| Mode | Limit |
|---|---|
| Scrolling | 32,000 pixels in the scrolling direction, or 300 scroll steps |
| Step by step | 40 steps per session |
| Region | At least 4 × 4 pixels. Smaller selections are canceled. |
| Video and GIF | At least 16 × 16 pixels |

## Related

- [Capture a region, a window, or the whole screen](../how-to/capture-region-window-screen.md)
- [How the capture overlay works](../explanation/capture-overlay.md)
