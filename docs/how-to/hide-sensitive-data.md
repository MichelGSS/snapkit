# Hide passwords and personal data

Screenshots often show more than you meant to share: email addresses, customer names, tokens, internal URLs. Hide them in the editor before you copy or save the image.

Choose the method that fits the content:

| Method | Result | Use it for |
|---|---|---|
| [Auto-redact](#redact-automatically) | Solid bars over the sensitive data SnapKit finds | A first pass over any screenshot |
| [Filled rectangle](#cover-an-area-by-hand) | A solid shape over an area you choose | Passwords, keys, names, and anything Auto-redact missed |
| [Blur or Pixelate](#blur-or-pixelate-low-risk-content) | Text that's hard to read | Content you want to play down, not secrets |
| [Cut out](#remove-a-strip-with-private-content) | The strip is removed from the image | Whole rows, columns, or blocks |

## Redact automatically

Auto-redact reads the image with text recognition on your computer. It covers email addresses, API keys and tokens, passwords that follow a label, card numbers, CPF and CNPJ numbers, phone numbers, and IP addresses.

1. Open the capture in the editor.
2. Select **Auto-redact** in the top bar.

   SnapKit places a solid black bar over each item it finds. The status bar shows how many items it covered.

3. Compare the bars with the image, line by line.
4. Cover anything that was missed, as described in the next section.

Each bar is an object, so you can move, resize, or delete it like any other annotation. To remove all the bars at once, press **Ctrl+Z** right after you run Auto-redact.

> [!IMPORTANT]
> Text recognition can miss small, stylized, or low-contrast text. Auto-redact also doesn't look for people's names, street addresses, or internal URLs. Always review the image yourself before you share it.

## Cover an area by hand

A filled rectangle replaces the area with a solid color, so nothing of the original shows in the copied or saved image.

1. In the editor, select **Rectangle**.
2. Select **Fill** in the options bar.
3. Select one of the color swatches.

   Swatches are fully opaque. A color you make yourself in **Other color** can be partly transparent and let the content show through.

4. If **Corners** is above 0, set it to 0 so the corners are covered too.
5. Drag over the information you want to hide.

If you're in quick annotation, press **Ctrl+E** first to continue in the editor. The quick annotation toolbar doesn't have **Fill** or **Auto-redact**.

> [!CAUTION]
> Don't use the **Eraser** over a cover. The eraser brings back the original pixels, including the ones you hid.

## Blur or pixelate low-risk content

**Blur** and **Pixelate** make text hard to read without drawing attention to it. The effect gets stronger as the area gets larger.

1. In the editor or the quick annotation toolbar, select **Pixelate** or **Blur**.
2. Drag over the content you want to play down.

> [!WARNING]
> Don't use **Blur** or **Pixelate** for passwords, keys, or personal data. Blurred or pixelated text can sometimes be reconstructed. Use a solid cover instead.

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
