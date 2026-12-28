# Find, reopen, and delete captures in the library

SnapKit keeps every capture and recording automatically, so you never lose a screenshot you copied and forgot to save. The library lives in the `Pictures/SnapKit` folder, as ordinary PNG, MP4, and GIF files.

## Open the library

Select **Library** in the top bar. The panel lists your captures, newest first, with a thumbnail, the title of the window that was in front, the date, and the size in pixels.

## Find a capture

Type in **Search by window, tag or date**. The list filters as you type.

- Search by window title: `excel`, `Firefox`, `Visual Studio Code`.
- Search by tag: `release-notes`.
- Search by date, in day/month/year format: `10/11`, `2026`, `10/11/2026`.

The search ignores capitalization. The line below the filters shows how many items match.

To narrow the list, select **All**, the star (favorites), **Img** (images), or **Vid** (videos).

## Name, tag, or favorite a capture

1. Right-click the capture.
2. Select **Rename & tags…** to change its title and tags, or **Favorite** to mark it with a star.

## Reopen a capture

Select a capture in the list. Images open in the editor, and videos open in the video editor.

Your earlier annotations are still objects, so you can move, change, or delete them. Changes are saved back to the library automatically.

> [!NOTE]
> SnapKit keeps the annotations in two extra files next to the capture. If one of them is missing, the final image opens instead, and its annotations can't be edited. See [How annotations work](../explanation/annotations.md#what-the-library-stores).

## Find the file on your computer

- To open the whole library folder, select **Folder** above the list.
- To show one capture's file, right-click it and select **Show in folder**.
- To copy the file itself, right-click the capture and select **Copy file**.

You can also drag a capture from the library into another app.

## Work with several captures

1. Hold **Ctrl** and select each capture. To select a range, hold **Shift** and select the last one.
2. In the bar that appears, select an action:

   | Button | Result |
   |---|---|
   | **Delete** | Deletes the selected captures |
   | **Export…** | Saves copies in a folder you choose |
   | **PDF** | Creates one PDF with a page for each image |
   | **Copy** | Copies the files |
   | **Combine V** / **Combine H** | Joins the images into one, stacked or side by side |

## Delete captures

Deleted captures go to the Recycle Bin (Trash on macOS and Linux).

- Right-click a capture and select **Move to Recycle Bin** (**Move to Trash** on macOS and Linux).
- Or select a capture, keep the pointer over the library, and press **Delete**. SnapKit selects the next capture, so you can press **Delete** again to remove several in a row.

> [!NOTE]
> A file you restore from the Recycle Bin or Trash contains the final image. Its annotations are part of the image and can't be edited anymore.

## Related

- [Copy, save, and reuse captures](copy-and-save.md)
- [Files and folders](../reference/files-and-folders.md)
