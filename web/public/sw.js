// Offline support: pages come from the network first, everything else from cache first.
// Built asset names carry a content hash, so a cached file is never stale.
const CACHE = 'uttt-v2';
const CORE = ['/', '/manifest.webmanifest', '/icon.svg', '/nets/legend-r1.i8'];

// Every file from the build (JS, CSS, WASM, the worker), so the computer can
// play offline even if it never moved while online.
async function buildFiles() {
  try {
    return await (await fetch('/precache.json', { cache: 'no-store' })).json();
  } catch {
    return []; // dev server has no manifest; cache-on-use still works
  }
}

self.addEventListener('install', (e) => {
  e.waitUntil(
    (async () => {
      const c = await caches.open(CACHE);
      // addAll fails on duplicates, so de-duplicate first.
      await c.addAll([...new Set([...CORE, ...(await buildFiles())])]);
    })(),
  );
  self.skipWaiting();
});

self.addEventListener('activate', (e) => {
  e.waitUntil(
    caches.keys().then((keys) => Promise.all(keys.filter((k) => k !== CACHE).map((k) => caches.delete(k)))),
  );
  self.clients.claim();
});

self.addEventListener('fetch', (e) => {
  const req = e.request;
  if (req.method !== 'GET' || new URL(req.url).origin !== self.location.origin) return;
  if (req.mode === 'navigate') {
    e.respondWith(
      fetch(req)
        .then((res) => {
          const copy = res.clone();
          caches.open(CACHE).then((c) => c.put('/', copy));
          return res;
        })
        .catch(() => caches.match('/')),
    );
    return;
  }
  e.respondWith(
    // ignoreVary: servers send "Vary: Origin", and module scripts carry an
    // Origin header the precached copies lacked, so a strict match always misses.
    caches.match(req, { ignoreVary: true }).then(
      (hit) =>
        hit ||
        fetch(req).then((res) => {
          if (res.ok) {
            const copy = res.clone();
            caches.open(CACHE).then((c) => c.put(req, copy));
          }
          return res;
        }),
    ),
  );
});
