# openmule website

The site at <https://openmule.net>: a landing page (`src/components/Landing.astro`, translated in `src/landing.mjs`) and the
documentation, built with [Astro](https://astro.build) and [Starlight](https://starlight.astro.build).

The documentation pages are the repository's own [`docs/`](../docs) files, loaded by
`src/repo-docs.mjs`: edit them there. Their links work on GitHub and are rewritten for the site.
The sidebar is in `astro.config.mjs`; a new page in `docs/` needs an entry there (pages in
`docs/adr/` and `docs/protocol/` are listed automatically). Notes that only matter inside the
repository stay off the site: see `REPO_ONLY` in `src/repo-docs.mjs`.

The guide (`docs/README.md` and `docs/guide/`) is translated in `docs/i18n/<language>/`, with the
same file names; the tests check that no page is missing. The rest is in English in every language.

```sh
npm ci
npm run dev      # http://localhost:4321
npm run build    # tests, then the static site in dist/
```

## Visit counts

`public/visits.js` counts page views: the page, the site that linked to it and any `utm_*` tags.
It uses no cookies or identifiers, and only daily totals are kept. It runs on openmule.net only,
so local and preview builds count nothing. The openmule client itself has no telemetry.

## Deployment

Cloudflare Workers serves `dist/` as static assets (`wrangler.jsonc`). The Worker is connected
to this repository with Workers Builds: root directory `website`, build command
`npm run build`, deploy command `npx wrangler deploy`. Pushes to `main` go live, and pull
requests get a preview URL.
