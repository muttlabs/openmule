# Library and sharing

**Library** lists the files you share: your finished downloads, always, and any other folder
you add under **Settings → Sharing and folders**, with its subfolders. *Rescan* looks
for changes now.

The first time, openmule reads every file completely to compute its hash. With a large folder
this takes a while, and files appear as they are ready.

You can share a whole disk: hidden files, recycle bins, system folders and the unfinished downloads
of other clients are left out.

Others can see and download what is in those folders. Don't share folders with personal files.

## Who gets your files

Uploads go through a queue. Those who uploaded more to you, and those who have waited longer, go
first. The queue survives a restart.

- **Priority**: each shared file can have its own. *Release* serves it before the queue, to
  spread something new.
- **Serve rare files first**: people asking for files with two complete sources or fewer get a
  slot before the queue. At most half the slots are used this way.

## Comments and ratings

In the details of a file you can rate it and leave a comment. Others see it when they ask for the
file. A low rating for a fake helps everyone.

## Links and collections

*Copy link* gives you the `ed2k://` link, to pass the file to anyone who uses these networks.
*Save as collection* writes the files on the list to an `.emulecollection` file that eMule and
aMule can open too.

## Renaming, moving and deleting

Right-click a file, or pick several and use the buttons that appear. Files only move between your
shared folders. Deleting is final: there is no recycle bin.

From a browser, *Save to this device* downloads the files to the device you are using;
several arrive as one ZIP.

## Temporary links

When you use openmule from a browser, *Temporary link* in the same menu makes an address for
one file that works without a password for an hour, a day or a week. Use it to open a video in VLC
or on a TV, or to give a file to someone.

Whoever has the address can get that file, and nothing else, until it expires. The only way to
withdraw it earlier is to remove the file.
