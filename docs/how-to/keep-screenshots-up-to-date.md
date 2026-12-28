# Keep documentation screenshots up to date

A documentation page often needs the same screenshot again after every release. SnapKit can capture the same area as last time, name the files in sequence, and run from a script.

## Capture the same area again

1. Capture a region once, as described in [Capture a region](capture-region-window-screen.md#capture-a-region).
2. When you need the same area again, select **Repeat** in the top bar. In the tray menu, the command is **Repeat last region**.

SnapKit takes a new shot of the same place on the screen, with the same size. What happens next follows [your choice for region captures](customize.md#choose-what-happens-after-a-region-capture): by default, the quick annotation toolbar opens over it. SnapKit remembers the last region after you close it.

**Repeat** is available after your first region capture. If the area is no longer on any monitor, capture a new one.

> [!TIP]
> To repeat from any app, turn on a shortcut for **Repeat last region** in **Preferences** > **Shortcuts for other modes**.

## Name the files in sequence

1. Open **Preferences** and go to **Capture**.
2. In **Name of new files:**, type a name such as `login-{nn}`. The buttons under the field add each placeholder.
3. Check the preview next to **Next:**.

The next captures in the library are `login-01.png`, `login-02.png`, and so on. **Save…** suggests the same name. To go back to date and time, select **Reset**. For the full list, see [File name placeholders](../reference/preferences.md#file-name-placeholders).

## Capture from a script

`snapkit --capture` takes a screenshot without opening a window. This example saves an area 1280 pixels wide and 720 pixels high, starting at the top-left corner of the main monitor:

```powershell
$snapkit = "$env:LOCALAPPDATA\Programs\SnapKit\snapkit.exe"
& $snapkit --capture --region 0,0,1280,720 --output docs\images\login.png | Write-Output
```

The command prints the path of the file. `--output` replaces the file that's already there, so the page that uses the image doesn't change.

To use the area of your last region capture, pass `--region last`. For every option, see [Capture without opening a window](../reference/command-line.md#capture-without-opening-a-window).

## Related

- [Command-line options](../reference/command-line.md)
- [Hide passwords and personal data](hide-sensitive-data.md)
- [Create a step-by-step guide for your documentation](../tutorials/step-by-step-guide.md)
