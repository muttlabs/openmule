# openmule · Brío (brand)

`sample.png` compares the wordmarks and the icon at 72, 48, 32, 24 and 16 px. In file names,
*light* and *dark* name the background the asset is for; *black* and *white* name the colour of
the silhouette.

## Identity
- Use `svg/wordmark-light.svg` on light backgrounds and `svg/wordmark-dark.svg` on dark ones. The
  letters are outlines. The PDFs are RGB vectors. PNGs are named by their width in pixels.
- Keep the mark facing right and its eye transparent. Leave at least a quarter of the icon's
  height clear around it. Below 140 px of wordmark width, use the symbol alone; 16 px minimum.
- Write openmule in lower case. The wordmark is Bricolage Grotesque, weight 720, tight
  spacing. UI text stays in Instrument Sans. The bundled web font is under the OFL (`font/`).
- Light: symbol `#0E7C7B`, text `#1B2230` on `#EEF1F4`. Dark: symbol `#5AE0CF`, text
  `#EEF1F4` on `#121722`. Violet and amber stay reserved for Kad and the queue.

## Where it is used
- Desktop (`apps/desktop/icons`): `desktop/icon.png`, `icon.ico`, `mac/openmule.icns` and
  the 32/128/256 px PNGs from `desktop/linux/hicolor` (icon name `openmule`).
- Tray (`apps/desktop/icons/tray`): macOS template image (`tray/openmuleTemplate@2x.png`),
  `tray/dark.ico` for the Windows taskbar, `png/icon-dark/32.png` for Linux panels
  (`tray/openmule-symbolic.svg` suits symbolic icon themes).
- Web (`ui/public`, tags in `ui/index.html`): adaptive SVG favicon, ICO fallback, touch and
  maskable icons, `site.webmanifest`.
- `community/`: Docker Hub / GitHub avatar, 1200×630 social preview, 1280×640 GitHub
  preview, 1500×500 header.
