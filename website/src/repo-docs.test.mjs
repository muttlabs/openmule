import assert from 'node:assert/strict';
import test from 'node:test';
import { entryId, rewriteLink, toEntry } from './repo-docs.mjs';

test('ids follow the docs tree', () => {
  assert.equal(entryId('docs/README.md'), 'docs');
  assert.equal(entryId('docs/adr/README.md'), 'docs/adr');
  assert.equal(entryId('docs/install.md'), 'docs/install');
});

test('links to docs become pages, other files GitHub links', () => {
  assert.equal(rewriteLink('install.md#docker', 'docs/README.md'), '/docs/install/#docker');
  assert.equal(rewriteLink('adr/README.md', 'docs/architecture.md'), '/docs/adr/');
  assert.equal(rewriteLink('../upstream.md', 'docs/adr/0001-license.md'), '/docs/upstream/');
  assert.equal(
    rewriteLink('../docker/compose.yaml', 'docs/install.md'),
    'https://github.com/muttlabs/openmule/blob/main/docker/compose.yaml',
  );
  assert.equal(rewriteLink('#first-steps', 'docs/install.md'), '#first-steps');
  assert.equal(rewriteLink('https://example.org/a.md', 'docs/install.md'), 'https://example.org/a.md');
});

test('the first heading becomes the title', () => {
  const e = toEntry('# Installing\n\nSee [ADR](adr/0008-x.md).\n', 'docs/install.md');
  assert.equal(e.title, 'Installing');
  assert.equal(e.body.trim(), 'See [ADR](/docs/adr/0008-x/).');
});
