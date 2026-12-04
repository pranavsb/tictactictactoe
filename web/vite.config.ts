import { readdirSync, statSync, writeFileSync } from 'node:fs';
import { join, relative } from 'node:path';
import { defineConfig, type Plugin } from 'vite';
import preact from '@preact/preset-vite';

// After the build, list every file in dist (app, worker, WASM, net) in
// precache.json, so the service worker can cache them all for offline play.
function precacheList(): Plugin {
  let outDir = 'dist';
  return {
    name: 'precache-list',
    apply: 'build',
    configResolved(c) {
      outDir = c.build.outDir;
    },
    closeBundle() {
      const files: string[] = [];
      const walk = (dir: string) => {
        for (const f of readdirSync(dir)) {
          const p = join(dir, f);
          if (statSync(p).isDirectory()) walk(p);
          else files.push('/' + relative(outDir, p));
        }
      };
      walk(outDir);
      const list = files.filter((f) => !f.endsWith('.html') && f !== '/precache.json' && f !== '/sw.js').sort();
      writeFileSync(join(outDir, 'precache.json'), JSON.stringify(list));
    },
  };
}

export default defineConfig({
  plugins: [preact(), precacheList()],
  worker: { format: 'es' },
  build: { target: 'es2022', assetsInlineLimit: 0 },
  // Dev and preview servers stay on this machine only.
  server: { host: '127.0.0.1', port: 5173, strictPort: true },
  preview: { host: '127.0.0.1', port: 4173, strictPort: true },
});
