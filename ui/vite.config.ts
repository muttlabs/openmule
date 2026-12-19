import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// `npm run dev` proxies the API to a local openmuled.
const api = process.env.OPENMULE_URL ?? "http://127.0.0.1:4680";

export default defineConfig({
  plugins: [svelte()],
  base: "./",
  build: { outDir: "dist", emptyOutDir: true, chunkSizeWarningLimit: 300 },
  server: { proxy: { "/api": api, "/mcp": api } },
});
