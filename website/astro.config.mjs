import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';
import { readdirSync } from 'node:fs';

// The pages of a folder under the repository's docs/, its README aside, by file name.
const docsIn = (dir) =>
  readdirSync(new URL(`../docs/${dir}/`, import.meta.url))
    .filter((f) => f.endsWith('.md') && f !== 'README.md')
    .sort()
    .map((f) => `docs/${dir}/${f.slice(0, -3)}`);

export default defineConfig({
  site: 'https://openmule.muttlabs.io',
  integrations: [
    starlight({
      title: 'openmule',
      description: 'A modern, open-source client for the eD2K and Kad file-sharing networks.',
      logo: {
        light: '../design/brand/svg/wordmark-light.svg',
        dark: '../design/brand/svg/wordmark-dark.svg',
        replacesTitle: true,
      },
      favicon: '/favicon.svg',
      social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/muttlabs/openmule' }],
      customCss: ['./src/styles/starlight.css'],
      sidebar: [
        {
          label: 'Using openmule',
          items: [
            { label: 'Overview', slug: 'docs' },
            { label: 'Installing and using', slug: 'docs/install' },
          ],
        },
        {
          label: 'The project',
          items: [
            { label: 'Roadmap', slug: 'docs/roadmap' },
            { label: 'Ideas for modern features', slug: 'docs/modern-features' },
            { label: 'UX principles', slug: 'docs/ux' },
            { label: 'eMule and aMule features', slug: 'docs/features' },
            { label: 'Upstream projects', slug: 'docs/upstream' },
            { label: 'Contributing', link: 'https://github.com/muttlabs/openmule/blob/main/CONTRIBUTING.md' },
          ],
        },
        {
          label: 'Development',
          items: [
            { label: 'Architecture', slug: 'docs/architecture' },
            { label: 'Releasing', slug: 'docs/releasing' },
            { label: 'Decisions', collapsed: true, items: [{ label: 'Overview', slug: 'docs/adr' }, ...docsIn('adr')] },
            { label: 'Protocol', collapsed: true, items: docsIn('protocol') },
          ],
        },
      ],
    }),
  ],
  // The logo, screenshots and docs live outside this folder, in the repository.
  vite: { server: { fs: { allow: ['..'] } } },
});
