// Serves the repository's own docs/*.md as the site's documentation, so they are written once.
import { readFile, readdir } from 'node:fs/promises';
import path from 'node:path';

const REPO = 'https://github.com/muttlabs/openmule';

/** docs/README.md → "docs", docs/adr/0001-license.md → "docs/adr/0001-license". */
export function entryId(repoPath) {
  return repoPath.replace(/\.md$/, '').replace(/\/README$/, '');
}

/**
 * Points a link written for GitHub at the site: another doc becomes its page,
 * anything else in the repository its file on GitHub.
 */
export function rewriteLink(target, fromRepoPath) {
  if (/^([a-z]+:|#|\/)/i.test(target)) return target;
  const [file, hash] = target.split('#');
  if (!file) return target;
  const resolved = path.posix.normalize(path.posix.join(path.posix.dirname(fromRepoPath), file));
  const anchor = hash ? `#${hash}` : '';
  if (resolved.startsWith('docs/') && resolved.endsWith('.md')) return `/${entryId(resolved)}/${anchor}`;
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

/** An Astro content loader for the Markdown files under `root/docs`. */
export function repoDocsLoader(root) {
  return {
    name: 'openmule-repo-docs',
    async load({ store, parseData, renderMarkdown }) {
      store.clear();
      const files = (await readdir(path.join(root, 'docs'), { recursive: true })).filter((f) => f.endsWith('.md'));
      for (const file of files) {
        const repoPath = `docs/${file.split(path.sep).join('/')}`;
        const { id, title, body } = toEntry(await readFile(path.join(root, repoPath), 'utf8'), repoPath);
        const data = await parseData({ id, data: { title, editUrl: `${REPO}/edit/main/${repoPath}` } });
        store.set({ id, data, body, rendered: await renderMarkdown(body) });
      }
    },
  };
}
