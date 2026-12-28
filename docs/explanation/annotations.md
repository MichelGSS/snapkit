# How annotations work

## Annotations are objects, not paint

When you draw an arrow in SnapKit, it isn't painted onto the image right away. SnapKit keeps a list of objects (each arrow, rectangle, text, marker, and blur) and redraws the image from the original capture every time something changes.

That design is what makes these things possible:

- **Change anything later.** Select an arrow you drew ten steps ago and change its color, or fix a typo in a callout.
- **Undo reliably.** Undo goes back to an earlier version of the whole list, so undoing a move or a color change is as reliable as undoing a new arrow.
- **Erase without damage.** The **Eraser** restores pixels from the original capture, so it never leaves a white hole.
- **Share a flat image.** Copying or saving draws every annotation into the pixels of a normal image. A solid cover, such as a redaction bar, replaces what's under it, so the copied or saved image doesn't contain the original.

## When annotations become part of the image

The object list is tied to the image's coordinate system. Some changes replace the whole image with a new one:

- **Crop** and **Cut out**
- Rotating, flipping, and resizing
- The border, the shadow, and the background mockup

After one of these, the earlier annotations are part of the new image and can't be selected anymore. That's why this guide recommends cropping and resizing first and annotating afterward.

## What the library stores

The library stores the final image as a PNG file, the same image you'd get with **Copy** or **Save…**. Any app can open it.

When you annotate or edit a capture, the library also keeps two files next to that PNG: the original image (`.base.png`) and the list of objects (`.snap.json`). That's how annotations stay editable: when you reopen the capture, SnapKit puts the objects back on top of the original. Annotations that were already part of the image, for example because you cropped it afterward, stay that way. The undo history isn't stored.

If either file is missing or can't be read, SnapKit opens the final PNG instead. You can add new annotations to it, but the old ones are part of the image.

The trade-off matters for private data. The `.base.png` file shows everything you covered, cut out, or cropped away. The image you copy, save, or export is flat and contains only what you see in the editor. Share that image, not the library folder. See [Files and folders](../reference/files-and-folders.md#capture-library).

While a capture is open in the editor, SnapKit saves the image back to the library automatically after you stop editing for a moment, so the library always has your latest version.

## Why blur isn't a safe way to hide text

Blur and pixelate don't remove information; they average it. The result still depends on the original text, and for short or predictable content, such as a code or a card number, someone can compare guesses against it. A solid bar has no such link to what it covers.

That's why **Auto-redact** uses solid, opaque bars, and why this guide recommends blur and pixelate only for content that isn't secret. See [Hide passwords and personal data](../how-to/hide-sensitive-data.md).

## Quick annotation uses the same model

Quick annotation is the same editor, drawn in place over the screen. That's why you can press **Ctrl+E** at any moment and continue in the full editor with every annotation still editable.

When you move or resize a quick annotation, SnapKit takes a new shot of the new area and shifts the object list to match, so your annotations stay editable through the change.

## Related

- [Change or remove an annotation](../how-to/change-annotations.md)
- [Editor tools and options](../reference/editor-tools.md)
