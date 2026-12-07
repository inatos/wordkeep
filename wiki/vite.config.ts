import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.dirname(fileURLToPath(import.meta.url));
const atheneumUi = path.resolve(root, '../../../packages/atheneum-ui/src');

export default defineConfig({
  plugins: [svelte()],
  base: process.env.VITE_WIKI_BASE || '/',
  resolve: {
    alias: [
      {
        find: /^@betwixt\/atheneum-ui$/,
        replacement: path.join(atheneumUi, 'index.ts'),
      },
      {
        find: /^@betwixt\/atheneum-ui\/(.*)$/,
        replacement: path.join(atheneumUi, '$1'),
      },
    ],
  },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
  },
  server: {
    port: 5174,
    proxy: {
      '/api': 'http://127.0.0.1:8787',
    },
  },
});
