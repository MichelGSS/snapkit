# Tutorial: Record a short demo and turn it into a GIF

In this tutorial, you record a short screen video with sound, pause it in the middle, trim the result, and turn the best part into an animated GIF. GIFs play everywhere, including in pull requests, chat apps, and documentation sites that don't accept video.

**Time:** about 10 minutes
**You need:** SnapKit installed. On Linux, you also need the [`ffmpeg` package](../how-to/install.md#optional-packages). A microphone is optional.

## Step 1: Pick the area to record

1. Open the app you want to show.
2. Open SnapKit and select **Video** in the top bar.
3. Select the app window, or drag to select only part of it.
4. If you dragged an area, adjust it if you need to (drag the middle to move it or the handles to resize it), and then press **Enter** or select **Capture**. Selecting a window confirms it right away.

A small panel appears next to the area, and an orange frame marks what will be recorded.

## Step 2: Choose the sound

In the panel:

- Keep **System sound** selected to record what plays through your speakers or headphones.
- Select **Microphone** if you want to narrate.

## Step 3: Record

1. Select **Record**.

   A 3-second countdown starts, and then the panel shows the elapsed time.

2. Do what you want to show. Speak if the microphone is on.
3. Select **Pause** whenever you need a break, for example to prepare the next part. Paused time isn't included in the video.
4. Select **Resume** to continue.
5. Select **Stop** when you're done.

SnapKit saves the video in its library and opens it in the video editor.

## Step 4: Watch the recording

Press the **Spacebar**, or select **Play**, to watch the video. Press it again to pause.

## Step 5: Trim the best part

1. On the timeline, drag the playhead to where the best part starts.
2. Select **Mark in**.
3. Drag the playhead to where the best part ends.
4. Select **Mark out**.
5. Select **Save clip to library**.

SnapKit saves the clip as a new video, opens it, and keeps the original recording.

## Step 6: Create a GIF

1. Select the **GIF** menu in the options bar above the video.
2. Under **Frames/s (FPS):**, choose **12 fps**. It's a good balance between smoothness and file size.
3. Under **Max width:**, choose **720 px**. It works well for documentation. Smaller widths make smaller files.
4. Select **Create GIF in library**.

SnapKit converts the clip and adds the GIF to the top of the library.

## Step 7: Use the GIF

1. If the library isn't open, select **Library** in the top bar.
2. Drag the GIF from the library into a pull request, a chat, or a document.

If the other app doesn't accept the file, right-click the GIF in the library, select **Show in folder**, and upload it from there.

## What you learned

- **Video** records an area of the screen as MP4, with system sound and microphone.
- You can pause and resume. Paused time is left out.
- The video editor trims recordings and converts them to GIF, and the original stays in the library.

## Next steps

- [Record the screen as video or GIF](../how-to/record-video-gif.md), including the **GIF** mode that records straight to a GIF.
- [How video recording works](../explanation/video-recording.md)
