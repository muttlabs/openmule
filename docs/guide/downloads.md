# Downloads

## Adding

Paste `ed2k://` links anywhere in the window, download from a [search](searching.md), or open an
eMule collection with **Library → Import collection**. If you finished or cancelled the
same file before, openmule asks first.

## Why isn't it downloading?

Select a download to see its parts and its sources. The usual states:

| State | Meaning |
|---|---|
| Looking for sources | nobody who has the file has been found yet |
| In queue | you are waiting in line at a source; this is normal |
| Sending to you | the source is uploading to you |
| Has nothing new | the source has no part that you are missing |
| Unreachable | the source doesn't answer; openmule tries again later |

What helps: a [High ID](high-id.md), sharing more, and files with more sources.

## Order and priority

- **Priority**: *High* downloads go before the others. *Auto* gives more to the
  files that few people have.
- **In order, for preview**: gets the beginning and the end first, then the rest in order, so
  you can [play it](playing.md) before it finishes.
- **Which parts to download first**, under Settings → Sharing and folders, applies to
  all downloads. The default finishes the parts already started, then takes the rarest.

## Categories

Create them under **Settings → Sharing and folders → Categories**. Each can send its
finished files to its own folder, which is shared too. They appear in the menu on the left; put a
download in one from its details.

## Several at once

Tick the boxes on the left, or use Ctrl+click (Cmd+click on a Mac) for one more and Shift+click
for a range. The buttons at the top, or a right click, then act on all of them.

| Key | Does |
|---|---|
| Ctrl+K, ⌘K | go to the box at the top |
| ↑ ↓ | move the selection; with Shift, extend it |
| Ctrl+A, ⌘A | select all |
| P | pause or resume |
| Delete | cancel |
| Esc | clear the selection |

## Errors in the data

Every part is checked when it arrives. When one is damaged, openmule finds the bad block and gets
only that block again. Clients that keep sending bad data are banned.
