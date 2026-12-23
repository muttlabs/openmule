import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import path from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { docsFiles, entryId, rewriteLink, toEntry } from './repo-docs.mjs';

const root = fileURLToPath(new URL('../..', import.meta.url));

test('ids follow the docs tree', () => {
  assert.equal(entryId('docs/README.md'), 'docs');
  assert.equal(entryId('docs/adr/README.md'), 'docs/adr');
  assert.equal(entryId('docs/guide/docker.md'), 'docs/guide/docker');
  assert.equal(entryId('docs/i18n/es/README.md'), 'es/docs');
  assert.equal(entryId('docs/i18n/es/guide/docker.md'), 'es/docs/guide/docker');
});

test('links to docs become pages, other files GitHub links', () => {
  assert.equal(rewriteLink('guide/docker.md#high-id', 'docs/README.md'), '/docs/guide/docker/#high-id');
  assert.equal(rewriteLink('adr/README.md', 'docs/architecture.md'), '/docs/adr/');
  assert.equal(rewriteLink('docker.md', 'docs/i18n/es/guide/daemon.md'), '/es/docs/guide/docker/');
  assert.equal(
    rewriteLink('../upstream.md', 'docs/adr/0001-license.md'),
    'https://github.com/muttlabs/openmule/blob/main/docs/upstream.md',
  );
  assert.equal(
    rewriteLink('../../docker/compose.yaml', 'docs/guide/docker.md'),
    'https://github.com/muttlabs/openmule/blob/main/docker/compose.yaml',
  );
  assert.equal(rewriteLink('#first-steps', 'docs/architecture.md'), '#first-steps');
  assert.equal(rewriteLink('https://example.org/a.md', 'docs/architecture.md'), 'https://example.org/a.md');
});

test('the first heading becomes the title', () => {
  const e = toEntry('# Installing\n\nSee [ADR](adr/0008-x.md).\n', 'docs/architecture.md');
  assert.equal(e.title, 'Installing');
  assert.equal(e.body.trim(), 'See [ADR](/docs/adr/0008-x/).');
});

test('every language has the whole guide', async () => {
  const files = await docsFiles(root);
  const guide = files.filter((f) => f === 'docs/README.md' || f.startsWith('docs/guide/')).map((f) => f.slice(5)).sort();
  const languages = new Set(files.filter((f) => f.startsWith('docs/i18n/')).map((f) => f.split('/')[2]));
  assert.ok(languages.size);
  for (const l of languages) {
    const prefix = `docs/i18n/${l}/`;
    assert.deepEqual(files.filter((f) => f.startsWith(prefix)).map((f) => f.slice(prefix.length)).sort(), guide, l);
  }
});

test('links between files of the repository lead somewhere', async () => {
  for (const file of await docsFiles(root)) {
    for (const [, target] of (await readFile(path.join(root, file), 'utf8')).matchAll(/\]\(([^)\s]+)\)/g)) {
      if (/^([a-z]+:|#|\/)/i.test(target)) continue;
      assert.ok(existsSync(path.join(root, path.dirname(file), target.split('#')[0])), `${file}: ${target}`);
    }
  }
});
