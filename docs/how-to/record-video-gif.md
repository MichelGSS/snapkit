# Record the screen as video or GIF

SnapKit records any area of the screen as an MP4 video with sound, or straight to an animated GIF.

| Mode | Output | Sound | Use it for |
|---|---|---|---|
| **Video** | MP4 (H.264 and AAC) | System sound and microphone | Demos with narration, bug reports, tutorials |
| **GIF** | Animated GIF | None | Short loops for pull requests, chats, and docs |

## Record a video

1. Select **Video** in the SnapKit top bar.
2. Select a window, or drag over an area and press **Enter** to confirm it.

   A panel appears next to the area, and an orange frame marks what will be recorded.

3. Choose the sound sources: **System sound**, **Microphone**, or both.
4. Select **Record**.

   A 3-second countdown starts. To skip it, select **Start now**.

5. Use **Pause** and **Resume** as needed. Paused time isn't included.
6. Select **Stop**.

SnapKit saves the video in the library and opens it in the video editor, where you can trim it, export it, or convert it to GIF. See [Trim a recording and convert it to GIF](trim-and-convert.md) and [Add zooms and a background to a recording](polish-recording.md).

To discard the recording before it starts, select **Cancel**.

## Record a GIF

1. Select **GIF** in the top bar.
2. Select a window, or drag over an area and press **Enter** to confirm it.
3. Select **Record GIF**.
4. Select **Stop** when you're done.

SnapKit converts the recording to a GIF at 12 frames per second, up to 960 pixels wide, and saves it in the library. It doesn't keep the intermediate video. To choose the frame rate and width yourself, record a video and [convert it](trim-and-convert.md#convert-to-gif).

## Change the recording settings

Before you select **Record**, the panel also lets you change these settings. SnapKit remembers your choices.

- **Frame rate:** 15, 24, 30, or 60 frames per second.
- **Quality:** **Standard**, **High**, or **Ultra**. Higher quality makes larger files.
- **Countdown:** **No countdown (0s)**, **Countdown 3s**, or **Countdown 5s**.
- **Cursor:** includes the mouse pointer.
- **Clicks:** highlights each mouse click.

## Tips for clean recordings

- **Record a small area.** Smaller areas make smaller files and are easier to read in documentation.
- **Turn off notifications** in your system settings, so pop-ups don't end up in the video.
- **Check your microphone** in the system sound settings before a long recording. If a sound source fails, SnapKit keeps recording without it and shows a warning.

## Related

- [Tutorial: Record a short demo and turn it into a GIF](../tutorials/demo-video-and-gif.md)
- [How video recording works](../explanation/video-recording.md)
