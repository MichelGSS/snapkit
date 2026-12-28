# Hide passwords and personal data

Screenshots often show more than you meant to share: email addresses, customer names, tokens, internal URLs. Hide them in the editor before you copy or save the image.

Choose the method that fits the content:

| Method | Result | Use it for |
|---|---|---|
| [Auto-redact](#redact-automatically) | A strong, irreversible blur over the sensitive data SnapKit finds | A first pass over any screenshot |
| [Blur or Pixelate](#cover-an-area-by-hand) | A strong blur or a mosaic over an area you choose | Passwords, keys, names, and anything Auto-redact missed |
| [Filled rectangle](#use-a-solid-color) | A solid shape over an area you choose | Covers that must be obvious to the reader |
| [Smart eraser](#erase-a-detail-without-leaving-a-mark) | The background continues over the area | Details that would distract the reader |
| [Cut out](#remove-a-strip-with-private-content) | The strip is removed from the image | Whole rows, columns, or blocks |

## Redact automatically

Auto-redact reads the image with text recognition on your computer. It covers email addresses, API keys and tokens, passwords that follow a label, card numbers, CPF and CNPJ numbers, phone numbers, and IP addresses.

1. Open the capture in the editor.
2. Select **Auto-redact** in the top bar.

   SnapKit places a strong blur over each item it finds. The status bar shows how many items it covered.

3. Check the image line by line.
4. Cover anything that was missed. See [Cover an area by hand](#cover-an-area-by-hand).

Each covered area is an object, so you can move, resize, or delete it like any other annotation. To remove them all at once, press **Ctrl+Z** right after you run Auto-redact.

SnapKit draws the blur from the color around the data, not from the data itself, so the original text can't be recovered from the copied or saved image. See [Why a cover can't be undone](../explanation/annotations.md#why-a-cover-cant-be-undone).

> [!IMPORTANT]
> Text recognition can miss small, stylized, or low-contrast text. Auto-redact also doesn't look for people's names, street addresses, or internal URLs. Always review the image yourself before you share it.

## Cover an area by hand

**Blur** and **Pixelate** replace the area with a strong blur or a mosaic. Like Auto-redact, they use only the colors around the area, so nothing of the original is in the copied or saved image.

1. In the editor or the quick annotation toolbar, select **Blur** or **Pixelate**.
2. Drag over the information you want to hide. Cover the whole text, with a little room around it.

### Use a solid color

A filled rectangle makes it obvious that something was covered.

1. In the editor, select **Rectangle**.
2. Select **Fill** in the options bar.
3. Select one of the color swatches.

   Swatches are fully opaque. A color you make yourself in **Other color** can be partly transparent and let the content show through.

4. If **Corners** is above 0, set it to 0 so the corners are covered too.
5. Drag over the information you want to hide.

If you're in quick annotation, press **Ctrl+E** first to continue in the editor. The quick annotation toolbar doesn't have **Fill** or **Auto-redact**.

> [!CAUTION]
> Don't use the **Eraser** over a cover. The eraser brings back the original pixels, including the ones you hid. The **Smart eraser** is a different tool and never does that.

## Erase a detail without leaving a mark

**Smart eraser** covers an area and continues the background over it. Use it for clutter, such as a notification badge or a stray label.

1. In the editor, select **Smart eraser** in the **Hide** group.
2. Drag over the detail, starting and ending on the background around it.

It works best on plain colors, gradients, and straight lines. Over a photo or a busy area, use **Blur** instead. The reader can't tell that something was removed, so use a visible cover when that matters.

## Remove a strip with private content

If a whole row of a table or a block of a page shouldn't appear at all, remove it.

1. In the editor, select **Cut out** in the **Image** group.
2. Drag down over the rows to remove a horizontal strip, or drag sideways to remove a vertical one.

SnapKit removes the strip and joins the two remaining parts.

## Before you share the image

- Check the whole image, including thumbnails, tab titles, notification badges, and the taskbar. Use [Crop](crop-resize-frame.md#crop) to remove areas you don't need.
- Share the image you copied, saved, or exported. It's flat and contains only what you see in the editor.
- Don't share the library folder itself. For each capture you edit, `Pictures/SnapKit` also holds a `.base.png` file with the original content, without any cover, cut, or crop. It lets you keep editing the capture later. See [Files and folders](../reference/files-and-folders.md#capture-library).

## Related

- [Crop, resize, rotate, and frame an image](crop-resize-frame.md)
- [Editor tools and options](../reference/editor-tools.md)
- [How annotations work](../explanation/annotations.md)
- [Why SnapKit is 100% local](../explanation/local-first.md)
