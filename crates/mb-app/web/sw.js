// Modalyx offline: network first. Online, every file comes from the server and a copy is kept;
// offline, the kept copy is used. A new version is therefore never hidden behind an old one.
// Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>
const CACHE = "modalyx";

// On a first visit the page and the program are downloaded before this file takes over: fetch them
// again here (from the browser's own cache, mostly), so one visit online is enough to work offline.
self.addEventListener("install", (e) => {
  self.skipWaiting();
  e.waitUntil(
    (async () => {
      const c = await caches.open(CACHE), page = await fetch("./");
      if (!page.ok) return;
      const html = await page.clone().text();
      await c.addAll([...new Set(html.match(/modalyx-[0-9a-f]+(_bg)?\.(js|wasm)/g) || [])]);
      await c.put("./", page);
      // Not needed to run: a failure here must not lose the program files.
      await Promise.all(["manifest.json", "icon-192.png"].map((f) => c.add(f).catch(() => {})));
    })().catch(() => {})
  );
});
self.addEventListener("activate", (e) => e.waitUntil(self.clients.claim()));

self.addEventListener("fetch", (e) => {
  const req = e.request;
  if (req.method !== "GET" || !req.url.startsWith(self.location.origin)) return;
  e.respondWith(
    fetch(req)
      .then((res) => {
        if (res.ok) {
          const copy = res.clone();
          caches.open(CACHE).then((c) => c.put(req, copy));
          // A fresh page names this version's program files: drop the files of older versions.
          if (req.mode === "navigate") {
            res.clone().text().then((html) =>
              caches.open(CACHE).then((c) =>
                c.keys().then((keys) => {
                  for (const k of keys) {
                    const f = new URL(k.url).pathname.split("/").pop();
                    if (/\.(js|wasm)$/.test(f) && !html.includes(f)) c.delete(k);
                  }
                })
              )
            );
          }
        }
        return res;
      })
      .catch(() => caches.match(req, { ignoreSearch: true }).then((r) => r || Response.error()))
  );
});
