# Editor tools and options

The editor has three parts:

- **Tool column** (left): every tool, in groups. It shows only icons until you select **Expand tool names**. To go back to icons, select **Collapse**.
- **Options bar** (above the image): **Undo**, **Redo**, the **Styles** and **Image** menus, the name of the current tool or of the selected annotations, and the controls that apply to them. With no annotation selected, it shows a one-line hint on how to use the tool.
- **Footer** (below the image): image size and zoom controls.

The top bar above the editor has these commands for the open capture:

| Button | Action |
|---|---|
| **Auto-redact** | Find sensitive data with OCR and cover each item with a strong, irreversible blur. See [Auto-redact](#auto-redact). |
| **Read text** | Recognize the text in the image and copy it |
| **Pin** | Keep the image on top of other windows |
| **Save…** | Save the image as PNG, JPEG, WebP, PDF, or BMP (**Ctrl+S**) |
| **Copy** | Copy the image to the clipboard (**Ctrl+C**) |

## Tools

| Group | Tool | How to use it | Options |
|---|---|---|---|
| Edit | **Select** | Click an annotation or a pasted image to move, resize, rotate, reorder, change, or delete it. Use **Ctrl+Click**, **Shift+Click**, or **Ctrl+A**, or drag on an empty area, to select several. Alignment guides appear while you drag. | See [Options for selected annotations](#options-for-selected-annotations) |
| | **Eraser** | Drag over an area to restore the original capture there. | **Thickness** |
| Draw | **Arrow** | Drag from the start to the target. | Color, **Thickness**, **Dashed**, **Two heads** |
| | **Line** | Drag from one end to the other. | Color, **Thickness**, **Dashed** |
| | **Rectangle** | Drag from corner to corner. | Color, **Thickness**, **Fill**, **Dashed**, **Corners** (0 to 64 px) |
| | **Ellipse** | Drag from corner to corner of its bounding box. | Color, **Thickness**, **Fill**, **Dashed** |
| | **Pen** | Drag to draw freehand. | Color, **Thickness** |
| Explain | **Text** | Click where the text starts and type. | Color, **Size**, **Background** |
| | **Callout** | Drag from the point to explain to where the balloon goes, then type. | Color, **Size**, **Style** |
| | **Step** | Each click places the next number or letter. | Color, **Size**, **Shape**, label type; **No.** when selected |
| | **Stamp** | Each click places the chosen symbol. | Color, **Size**, **Symbol** |
| Highlight | **Highlighter** | Drag over text to mark it with translucent yellow. | Color when selected |
| | **Spotlight** | Drag over the area that should stay bright. | None |
| | **Magnifier** | Drag over a detail. You can move and resize the enlarged copy. | **Zoom** |
| Hide | **Pixelate** | Drag over an area to cover it with a mosaic. It uses only the colors around the area. | None |
| | **Blur** | Drag over an area to cover it with a strong blur. It uses only the colors around the area. | None |
| | **Smart eraser** | Drag over a detail to cover it and continue the background over it. | None |
| Image | **Crop** | Drag over the part of the image to keep. | None |
| | **Cut out** | Drag down to remove a horizontal strip, or sideways to remove a vertical one. | None |
| | **Grab text** | Drag over text to recognize and copy it. | None |

An image you paste with **Ctrl+V** becomes a layer you can move, resize, and rotate.

The quick annotation toolbar has a subset of these tools: **Select**, **Arrow**, **Rectangle**, **Pen**, **Highlighter**, **Text**, **Step**, **Pixelate**, and **Blur**. It also has color swatches, an eyedropper (**I**), a thickness slider, **Undo**, **Copy**, **Pin** (**P**), **Save**, and **Editor**. It doesn't have **Fill** or **Auto-redact**.

## Options for selected annotations

| Selection | Options |
|---|---|
| One annotation | The options of its tool, plus **0°** (reset the rotation, shown when the annotation is rotated), **Bring forward**, **Send backward**, **Bring to front**, **Send to back**, **Duplicate**, and **Delete** |
| Two or more | Color, **Align left**, **Align horizontal center**, **Align right**, **Align top**, **Align vertical middle**, **Align bottom**, **Duplicate**, and **Delete** |
| Three or more | Also **Distribute horizontally** and **Distribute vertically** |

## Auto-redact

| Property | Value |
|---|---|
| What it covers | Email addresses, API keys and tokens, passwords and other values that follow a label, card numbers, CPF and CNPJ numbers, phone numbers, and IPv4 addresses |
| What it doesn't look for | People's names, street addresses, internal URLs |
| Result | A very strong blur over each item, drawn from the color around it. Nothing of the original pixels is in the copied or saved image. |
| Undo | One step for all the covered areas |
| Editing | Each covered area is an object you can move, resize, or delete, also after you reopen the capture from the library |
| Processing | Local OCR. Nothing leaves your computer. |

OCR can miss text, so always review the image. See [Hide passwords and personal data](../how-to/hide-sensitive-data.md).

## Option values

| Option | Values |
|---|---|
| **Thickness** / **Size** | 1 to 24 |
| **Corners** (Rectangle) | 0 to 64 pixels |
| **Zoom** (Magnifier) | 1 to 24, which enlarges the copy from about 1.6× to 4.5× |
| **Style** (Callout) | **Rounded**, **Square**, **Outline** |
| **Shape** (Step) | **Circle**, **Square**, **Diamond**, **Hexagon**, **Pin** |
| Label type (Step) | **1 2 3**, **A B C**, **a b c** |
| **No.** (selected Step) | 1 to 999 |
| **Symbol** (Stamp) | **Check**, **Wrong**, **Warning**, **Info**, **Question**, **Star**, **Plus**, **Minus**, **Right arrow**, **Left arrow**, **Up arrow**, **Down arrow**, **Heart**, **Flag**, **Pushpin**, **Cursor** |
| Color | Palette swatches, **Other color** for any color, or the eyedropper (**I**) to pick a color from the image |
| Rotation | Any angle, with the handle above the annotation. **Shift** snaps to steps of 45°. |

## Styles menu

| Item | Action |
|---|---|
| A style name | Switch to that style's tool and options |
| **×** next to a style | Delete the style |
| **Name (optional)** and **Save** | Save the current tool and options as a new style |

## Image menu

| Item | Action |
|---|---|
| **Paste image as layer (Ctrl V)** | Add the image on the clipboard as a layer |
| **Auto-redact sensitive data (OCR)** | The same as **Auto-redact** in the top bar. See [Auto-redact](#auto-redact). |
| **Rotate left** / **Rotate right** | Rotate the whole image 90 degrees |
| **Flip horizontally** / **Flip vertically** | Mirror the whole image |
| **Size** (width × height, in pixels), **Keep proportions**, **Apply size** | Resize the whole image, up to 20,000 pixels per side |
| **Frame**: width in pixels and **Border in the current color** | Add a solid border |
| **Shadow** | Add a white margin with a soft drop shadow |
| **Background mockup**: gradient, **Padding** (8 to 200), **Corners** (0 to 64), **Shadow** (0 to 64), **Apply background** | Place the image over a gradient, with rounded corners and a soft shadow |

## Footer

| Control | Action |
|---|---|
| Image size | Width × height of the image, in pixels |
| **−** / **+** | Zoom out (**Ctrl+Minus**) / zoom in (**Ctrl+Plus**), with the current zoom percentage between them |
| **Fit** | Fit the whole image in the window (**Ctrl+0**) |
| **100%** | Actual size (**Ctrl+1**) |

## Related

- [Keyboard shortcuts](keyboard-shortcuts.md#editor)
- [How annotations work](../explanation/annotations.md)
