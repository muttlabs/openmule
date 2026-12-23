// Serves the repository's own docs/*.md as the site's documentation, so they are written once.
import { readFile, readdir } from 'node:fs/promises';
import path from 'node:path';

const REPO = 'https://github.com/muttlabs/openmule';

/** Working notes: in the repository, but not on the site. */
const REPO_ONLY = new Set(['features', 'modern-features', 'roadmap', 'upstream', 'ux'].map((f) => `docs/${f}.md`));

/** docs/README.md → "docs", docs/i18n/es/guide/docker.md → "es/docs/guide/docker". */
export function entryId(repoPath) {
  return repoPath
    .replace(/\.md$/, '')
    .replace(/\/README$/, '')
    .replace(/^docs\/i18n\/([^/]+)/, '$1/docs');
}

/** The Markdown files under `root/docs`, as paths in the repository. */
export async function docsFiles(root) {
  const files = await readdir(path.join(root, 'docs'), { recursive: true });
  return files.filter((f) => f.endsWith('.md')).map((f) => `docs/${f.split(path.sep).join('/')}`);
}

/**
 * Points a link written for GitHub at the site: a published doc becomes its page,
 * anything else in the repository its file on GitHub.
 */
export function rewriteLink(target, fromRepoPath) {
  if (/^([a-z]+:|#|\/)/i.test(target)) return target;
  const [file, hash] = target.split('#');
  if (!file) return target;
  const resolved = path.posix.normalize(path.posix.join(path.posix.dirname(fromRepoPath), file));
  const anchor = hash ? `#${hash}` : '';
  if (resolved.startsWith('docs/') && resolved.endsWith('.md') && !REPO_ONLY.has(resolved)) return `/${entryId(resolved)}/${anchor}`;
  return `${REPO}/blob/main/${resolved}${anchor}`;
}

/** Splits off the first "# Title" line, which Starlight renders itself, and rewrites the links. */
export function toEntry(markdown, repoPath) {
  const heading = markdown.match(/^# (.+)$/m);
  const title = heading ? heading[1].trim() : entryId(repoPath).split('/').pop();
  const body = (heading ? markdown.replace(heading[0], '') : markdown).replace(
    /\]\(([^)\s]+)\)/g,
    (_, target) => `](${rewriteLink(target, repoPath)})`,
  );
  return { id: entryId(repoPath), title, body };
}

/** An Astro content loader for the published files of `root/docs`. */
export function repoDocsLoader(root) {
  return {
    name: 'openmule-repo-docs',
    async load({ store, parseData, renderMarkdown }) {
      store.clear();
      for (const repoPath of (await docsFiles(root)).filter((f) => !REPO_ONLY.has(f))) {
        const { id, title, body } = toEntry(await readFile(path.join(root, repoPath), 'utf8'), repoPath);
        const data = await parseData({ id, data: { title, editUrl: `${REPO}/edit/main/${repoPath}` } });
        store.set({ id, data, body, rendered: await renderMarkdown(body) });
      }
    },
  };
}
