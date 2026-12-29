import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';
import { readdirSync } from 'node:fs';
import { LANGUAGES } from './src/languages.mjs';

// The pages of a folder under the repository's docs/, its README aside, by file name.
const docsIn = (dir) =>
  readdirSync(new URL(`../docs/${dir}/`, import.meta.url))
    .filter((f) => f.endsWith('.md') && f !== 'README.md')
    .sort()
    .map((f) => `docs/${dir}/${f.slice(0, -3)}`);

const BLOB = 'https://github.com/muttlabs/openmule/blob/main';

// A sidebar text with its translations, in the order of LANGUAGES.
const text = (label, translated) => ({
  label,
  translations: Object.fromEntries(Object.values(LANGUAGES).map(({ lang }, i) => [lang, translated[i]])),
});

// Pages of docs/guide/: the sidebar shows their titles, in the reader's language.
const guide = (...pages) => pages.map((p) => `docs/guide/${p}`);

export default defineConfig({
  site: 'https://openmule.net',
  redirects: {
    // Pages that were on the site before.
    '/docs/install': '/docs/',
    ...Object.fromEntries(
      ['features', 'modern-features', 'roadmap', 'upstream', 'ux'].map((p) => [`/docs/${p}`, `${BLOB}/docs/${p}.md`]),
    ),
  },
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
      locales: { root: { label: 'English', lang: 'en' }, ...LANGUAGES },
      social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/muttlabs/openmule' }],
      customCss: ['./src/styles/starlight.css'],
      head: [{ tag: 'script', attrs: { type: 'module', src: '/visits.js' } }],
      sidebar: [
        {
          ...text('Get started', ['Empezar', 'Commencer', 'Loslegen', 'Per iniziare', 'Para começar', '开始使用']),
          items: [
            { ...text('Overview', ['Índice', 'Sommaire', 'Übersicht', 'Indice', 'Índice', '概览']), slug: 'docs' },
            ...guide('desktop', 'daemon', 'docker', 'first-steps', 'updates'),
          ],
        },
        {
          ...text('Use it', ['Usarlo', 'L’utiliser', 'Benutzen', 'Usarlo', 'Como usar', '日常使用']),
          items: guide('searching', 'downloads', 'library', 'playing', 'friends'),
        },
        {
          ...text('Connection and safety', [
            'Conexión y seguridad', 'Connexion et sécurité', 'Verbindung und Sicherheit',
            'Connessione e sicurezza', 'Conexão e segurança', '连接与安全',
          ]),
          items: guide('high-id', 'network', 'protection'),
        },
        {
          ...text('Remote control and automation', [
            'Control remoto y automatización', 'Contrôle à distance et automatisation', 'Fernsteuerung und Automatisierung',
            'Controllo remoto e automazione', 'Controle remoto e automação', '远程控制与自动化',
          ]),
          items: guide('remote-access', 'notifications', 'sonarr-radarr', 'ai-assistants', 'api'),
        },
        {
          ...text('Reference', ['Referencia', 'Référence', 'Referenz', 'Riferimento', 'Referência', '参考']),
          items: guide('configuration', 'troubleshooting'),
        },
        {
          ...text('Development', ['Desarrollo', 'Développement', 'Entwicklung', 'Sviluppo', 'Desenvolvimento', '开发']),
          collapsed: true,
          items: [
            { label: 'Architecture', slug: 'docs/architecture' },
            { label: 'Releasing', slug: 'docs/releasing' },
            { label: 'Decisions', collapsed: true, items: [{ label: 'Overview', slug: 'docs/adr' }, ...docsIn('adr')] },
            { label: 'Protocol', collapsed: true, items: docsIn('protocol') },
            { label: 'Roadmap', link: `${BLOB}/docs/roadmap.md` },
            { label: 'Contributing', link: `${BLOB}/CONTRIBUTING.md` },
          ],
        },
      ],
    }),
  ],
  // The logo, screenshots and docs live outside this folder, in the repository.
  vite: { server: { fs: { allow: ['..'] } } },
});
