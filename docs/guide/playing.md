# Playing and previewing

When you use openmule from a browser, you can watch and listen without downloading the file to
your device. On the computer where the files are, the desktop app opens them with your usual
programs.

## Videos and music

Choose **Play** on a file in **Library** or **Transfers**. It works while the file
downloads: turn on *In order, for preview* so that the beginning arrives first. The details of the
download then tell you when it can play to the end without cuts at the current speed.

- What your browser can play is sent as it is. The rest (AVI, WMV, MKV with AC-3 or DTS sound…)
  is converted on the fly with `ffmpeg`. The Docker image includes it; with the daemon, install
  it so that it is in the `PATH`.
- Converting only the sound is light work. Converting the picture needs a reasonably fast
  processor.
- Files longer than ten minutes continue where you left them in that browser, and the next
  episode or song in the folder follows by itself.
- You can choose the audio track when there are several.

## Subtitles

The player lists the text subtitles inside the video, and the `.srt` and `.vtt` files next to it
with the same name (`Film.srt`, `Film.es.srt`). Picture subtitles, such as those of DVD and
Blu-ray, are not shown.

## Other files

**Preview** shows pictures, PDFs, text, and the names inside ZIP and RAR files. The details of
a video show a few frames, its resolution, and the languages of its sound and subtitles.

To watch on a TV or in VLC, use a temporary link: see [Library and sharing](library.md).

An access token that can only look can't open files.
