// Offline support. Pages are fetched network-first so new versions arrive at once;
// hashed assets and fonts are cached on first use.
// v2: v1 could hold API responses and the admin page; activating v2 deletes it.
const CACHE = 'brass-heavens-v3';

self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', (e) => {
  e.waitUntil(
    caches.keys().then((keys) => Promise.all(keys.filter((k) => k !== CACHE).map((k) => caches.delete(k)))).then(() => self.clients.claim()),
  );
});

self.addEventListener('fetch', (e) => {
  const req = e.request;
  const url = new URL(req.url);
  // The API (playtest data, admin) always goes to the network and is never stored.
  if (req.method !== 'GET' || url.origin !== location.origin || url.pathname.startsWith('/api/')) return;
  if (req.mode === 'navigate') {
    // Only the game's own page is kept for offline play; other pages (the admin page) go to the network.
    if (url.pathname !== '/' && url.pathname !== '/index.html') return;
    e.respondWith(networkFirst(req, '/'));
    return;
  }
  // The Harmonist's worker files keep their names across versions, so they must not be served stale.
  if (url.pathname.startsWith('/harmonist-worker')) {
    e.respondWith(networkFirst(req, req));
    return;
  }
  e.respondWith(
    caches.match(req).then(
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

/** The network's answer, kept for offline use; the kept copy only when the network fails. */
function networkFirst(req, key) {
  return fetch(req)
    .then((res) => {
      if (res.ok) {
        const copy = res.clone();
        caches.open(CACHE).then((c) => c.put(key, copy));
      }
      return res;
    })
    .catch(() => caches.match(key));
}
