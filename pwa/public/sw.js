const cacheName = "gotham-journal-1";
const shell = [
  "/",
  "/app.js",
  "/style.css",
  "/manifest.webmanifest",
  "/192.png",
  "/512.png",
];
self.oninstall = (event) =>
  event.waitUntil(caches.open(cacheName).then((cache) => cache.addAll(shell)));
self.onactivate = (event) => event.waitUntil(self.clients.claim());
self.onfetch = (event) => {
  const url = new URL(event.request.url);
  if (
    url.origin !== location.origin ||
    !shell.includes(url.pathname) ||
    event.request.method !== "GET"
  )
    return;
  event.respondWith(
    (async () => {
      const cache = await caches.open(cacheName);
      try {
        const response = await fetch(event.request);
        if (response.ok) await cache.put(url.pathname, response.clone());
        return response;
      } catch {
        return cache.match(url.pathname);
      }
    })(),
  );
};
