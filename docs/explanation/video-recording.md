# How video recording works

SnapKit records the picture with FFmpeg and the sound itself. The two are joined when you stop.

## Picture and sound, recorded apart

During a recording:

- **FFmpeg** captures only the picture of the area and encodes it as H.264. It uses the screen grabber of each system: Desktop Duplication on Windows, AVFoundation on macOS, and X11 on Linux. On Windows, an area that spans two monitors or is on a rotated one is recorded with GDI instead, which gets fewer frames per second. The bit rate depends on the area and on the quality you choose: about 8 Mbit/s for 1920 × 1080 at **High**.
- **SnapKit** records the system sound and the microphone, converts both to 48 kHz stereo, and mixes them into a WAV file.

When you stop, FFmpeg copies the picture without re-encoding it and adds the sound as AAC, producing one MP4 file.

Recording sound and picture in the same FFmpeg process makes the screen capture drop frames, because FFmpeg holds the picture back while it waits for audio. Recording them apart keeps the picture smooth.

## Keeping sound and picture in sync

Windows sends no system sound at all while nothing is playing. If SnapKit simply wrote what it received, a silent minute would vanish from the audio file and everything after it would drift out of sync.

So the audio recording follows the clock: at every moment, SnapKit writes exactly as many samples as the elapsed time requires, filling with silence whatever didn't arrive. The length of the audio file always matches real time.

FFmpeg takes a few tenths of a second to start, so the audio starts slightly earlier. SnapKit notes the time of the first frames by the computer's clock, and drops the audio from before that moment when the two are joined.

## Pausing

FFmpeg can't pause a screen capture. When you select **Pause**, SnapKit closes the current part. **Resume** starts a new part. When you stop, the parts are joined without re-encoding, so pausing doesn't cost quality.

## Trimming and GIFs

- **Save clip to library** re-encodes the chosen range, so the cut is accurate to the frame.
- **Create GIF** builds a palette from the clip's own colors first, then uses it to encode the GIF. A palette made for the video avoids the banding and dithering of generic GIF palettes.

## Zooms and the path of the pointer

While recording a video, SnapKit also notes where the pointer is, about 30 times per second, and where you click. It uses the same clock, so the path matches the picture. **Auto zoom** and **Highlight clicks** read it.

The path is a small file next to the video, described in [Files and folders](../reference/files-and-folders.md#capture-library). It has only positions inside the recorded area: no keys, no window names, and nothing from outside the area.

Zooms, backgrounds, and highlighted clicks are drawn by SnapKit when you save: one FFmpeg process decodes the video, SnapKit draws each frame, and another process encodes it.

## Monitor scaling

On Windows, SnapKit declares that it's aware of per-monitor scaling, so FFmpeg receives real pixel coordinates. Without that, Windows would report scaled coordinates on monitors that aren't at 100%, and the recorded area would come out shifted and blurry.

## Related

- [Record the screen as video or GIF](../how-to/record-video-gif.md)
- [Trim a recording and convert it to GIF](../how-to/trim-and-convert.md)
