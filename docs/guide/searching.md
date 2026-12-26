# Searching

Type a few words in the box at the top of any page, or in **Search**, and press Enter.
openmule asks eD2K servers and Kad at once, and results appear as they answer.

- More sources means a faster download.
- *More results* asks further.
- Few or no results? Use fewer words, or other ones: a search finds words in file names.

## Filters

You can set the file type, the minimum and maximum size, the extension, the least number of
sources, and the network to search. *Only with complete sources* and *Hide files I have*
narrow the list you already got.

## Tabs

Each search opens in its own tab. Searching for the same thing again refreshes its tab. Close
one with its **×**, a middle click or the Delete key, or all with *Close all searches*. Past twelve tabs, the oldest close by
themselves. All windows connected to the same openmule show the same tabs.

## Likely fakes

openmule marks results that look suspicious and hides the ones that look fake:

- programs that pretend to be a video, a song or a document
- files far too small for what they say they are
- the same file shared under unrelated names
- files that other users rated as fake

Untick *Hide likely fakes* to see them. Nothing can spot every fake: check the comments in a
download's details, and be careful with programs.

## Saved searches

*Save search* keeps a search and repeats it every 6 hours. openmule tells you when files turn
up that it had not shown you before, on your [phone](notifications.md) too if you want.

In `openmule.toml` you can choose how often, from 1 to 168 hours:

```toml
[[saved_searches]]
text = "debian netinst"
type = "Iso"          # optional: Audio, Video, Image, Doc, Pro, Arc, Iso
min_size = 100000000  # optional, in bytes
every_hours = 12
```
