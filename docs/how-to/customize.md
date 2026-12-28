# Customize SnapKit

You can change the capture shortcuts, the interface language and colors, and how SnapKit behaves when you close it or start your computer. All of these are in **Preferences**.

To open them, select the **Preferences** icon at the right end of the top bar.

## Change the capture shortcut

The default shortcut for a region capture is **Alt+Shift+S**. It works from any app.

1. Under **Global capture shortcut (region)**, select the modifier keys you want: **Ctrl**, **Alt**, **Shift**, or **Win**. On macOS, these are **Control**, **Option**, **Shift**, and **Command**.
2. In the key list, select a letter, a digit, a function key (**F1** to **F12**), or **PrintScreen**.
3. Select **Apply shortcuts**.

The status bar shows the new shortcut. If another app already uses that combination, SnapKit keeps the previous one and tells you why.

> [!TIP]
> To use the **Print Screen** key on its own, select **PrintScreen** with no modifiers. If Windows opens its own Snipping Tool instead, turn off **Use the Print screen key to open screen capture** in **Settings** > **Accessibility** > **Keyboard**.

**PrintScreen** isn't available on macOS. A single letter or digit without a modifier isn't accepted, because it would block normal typing.

### Add shortcuts for other capture modes

**Full screen**, **All screens**, **Scrolling**, **Panoramic**, **Step by step**, **Video**, and **Repeat last region** can each have their own global shortcut. They're off by default.

1. Expand **Shortcuts for other modes**.
2. Turn on the mode you want.
3. Select its modifier keys and its key.
4. Select **Apply shortcuts**.

## Change the language

Under **Language:**, select **English** or **Português**. The interface and the tray menu switch immediately.

The first time you run SnapKit, it follows your system language: Portuguese if your system is in Portuguese, English otherwise.

## Change the color theme

Under **Interface theme (updates colors right away):**, select a theme. The colors of the window, the editor, and the capture frame change immediately. See the [list of themes](../reference/preferences.md#interface-themes).

## Choose what happens after a region capture

Under **After choosing the region:**, select one of these options:

- **Annotate right there (Enter copies)** (default): the capture stays on the screen with a small toolbar, and **Enter** copies it. You can still move and resize the area. See [quick annotation](quick-annotation.md).
- **Capture right away (copies immediately)**: SnapKit takes the shot when you release the mouse, copies it, and keeps it in the library. Nothing opens.
- **Adjust the area first (opens in the editor)**: you can move and resize the area. Press **Enter** to confirm, and the capture opens in the full editor.

## Choose how files are named

New files are named with the date and time. To change that, type a name in **Name of new files:**, and use the buttons under it to add the date, the time, the window title, or a number. For example, `login-{nn}` gives `login-01.png`, `login-02.png`, and so on. See [File name placeholders](../reference/preferences.md#file-name-placeholders).

## Keep SnapKit in the tray

**Closing the window keeps SnapKit in the tray** is on by default. When it's on, closing the window only hides it, and the capture shortcuts keep working. To quit SnapKit, right-click the tray icon and select **Quit**.

Turn it off if you want closing the window to quit SnapKit. On macOS, the option mentions the menu bar instead of the tray.

## Start SnapKit when you sign in

Turn on the option for your system:

- **Windows:** **Start with Windows (in the tray)**
- **macOS:** **Start at login (in the menu bar)**
- **Linux:** **Start with system (in the tray)**

SnapKit then starts hidden when you sign in, so the shortcuts are always ready.

## Related

- [Preferences reference](../reference/preferences.md)
- [Keyboard shortcuts](../reference/keyboard-shortcuts.md)
