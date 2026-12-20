# Design

## Brand (`brand/`)

The openmule logo, wordmark, app and tray icons, favicons and social images, with usage
notes and colours: see [brand/README.md](brand/README.md). The logo is an original
mule mark; it reuses no eMule or aMule artwork.

## Mockups (`mockups/`)

Static HTML/CSS mockups of the main views (transfers, search, library, network,
statistics, settings) in light and dark themes. Open `mockups/index.html`, or
see the renders in `mockups/png/` (`<view>-<theme>.png`, 1440×900).
`mockups/png/overview-light.png` and `overview-dark.png` show all views at once.

Direction:

- **Signature element: the part "trail".** eMule's colored chunk bar is
  rebuilt as a segmented bar. It shows which parts are downloaded,
  downloading now, available, rare, or held by nobody. It appears small in
  lists and large in the detail drawer. Everything else stays quiet.
- **Palette.** Cool slate surfaces. Trail teal `#0E7C7B` marks eD2K and
  primary actions, dusk violet `#6B58D3` marks Kad, and saddle amber
  `#C98A2B` marks waiting and rare. Dark-theme equivalents are in `app.css`.
- **Type.** Bricolage Grotesque for headings and the wordmark, Instrument Sans
  for the UI. Numbers use tabular figures.
- **Structure.**
  - A sidebar holds navigation, live speed meters and network state.
  - A single Add box accepts links and searches (⌘K).
  - Tables are the main surface; the detail drawer explains *why*, for
    example corruption recovered or LowID via buddy.
- **Copy.** Plain language for users ("Open ports on the router
  automatically", not "UPnP"). Technical terms appear in secondary text.

The mockups were the starting point for the real UI (the Svelte app in `ui/`, see
ADR 0004), which has since moved on; they are kept as a visual reference.

## Early logo sketches (`logo/`)

Four early options, all built around the mule, from before the final brand above was
drawn. Kept for reference only.

| Option | File | Idea |
|---|---|---|
| A · Trailhead | `a-trailhead.svg` | front-facing mule head with long ears; friendliest and most literal |
| B · Ears | `b-ears.svg` | ears carry the download and upload arrows in the eD2K and Kad colors |
| C · Monogram | `c-monogram.svg` | a lowercase "m" whose arches grow mule ears |
| D · Pack network | `d-packnet.svg` | low-poly mule profile with a Kad-style node graph on the neck |

`*-512.png` files are raster previews. `preview.png` (from `preview.html`)
shows each option with the wordmark on light and dark backgrounds and at 64,
32 and 16 px.
