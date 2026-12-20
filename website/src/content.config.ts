import { defineCollection } from 'astro:content';
import { docsSchema } from '@astrojs/starlight/schema';
import { fileURLToPath } from 'node:url';
import { repoDocsLoader } from './repo-docs.mjs';

export const collections = {
  docs: defineCollection({
    loader: repoDocsLoader(fileURLToPath(new URL('../..', import.meta.url))),
    schema: docsSchema(),
  }),
};
