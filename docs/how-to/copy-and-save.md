# Copy, save, and reuse captures

When a capture opens in the editor, SnapKit has already copied it to the clipboard and kept it in the library. In quick annotation, that happens when you copy, save, or continue in the editor. Use these options to get the image where you need it.

## Copy to the clipboard

- In quick annotation, press **Enter** or **Ctrl+C**.
- In the editor, select **Copy** in the top bar, or press **Ctrl+C**. The copy includes every annotation.

Then press **Ctrl+V** in any app: Word, Google Docs, Confluence, Notion, Slack, Teams, Outlook, Jira, GitHub, and so on.

## Save as a file

- In quick annotation, press **Ctrl+S**.
- In the editor, select **Save…** in the top bar, or press **Ctrl+S**.

Choose a folder, a name, and a file type: PNG, JPEG, WebP, PDF, or BMP. For screenshots, keep PNG. It's lossless, so text stays sharp.

> [!TIP]
> Name files after what they show, such as `settings-enable-sync.png`. It makes them easier to find in a documentation repository.

## Get the file from the library

Every capture is already a PNG file in `Pictures/SnapKit`, with your annotations included. From the library, you can:

- Drag the capture into another app.
- Right-click it and select **Copy file**, and then paste the file where you need it.
- Right-click it and select **Show in folder** to find the file on your computer.

## Paste into Markdown documentation

1. Save the capture as a PNG file in your documentation's images folder.
2. Reference it in your Markdown file:

   ```markdown
   ![Settings page with the Sync option turned on](images/settings-enable-sync.png)
   ```

Write alternative text that describes what the image shows, for readers who use screen readers.

## Related

- [Find, reopen, and delete captures in the library](library.md)
- [Hide passwords and personal data](hide-sensitive-data.md)
