/// <reference types="@sveltejs/kit" />
/// <reference no-default-lib="true"/>
/// <reference lib="esnext" />
/// <reference lib="webworker" />

// Service worker de l'application installable (PWA) : les fichiers de
// l'interface sont gardés en cache, l'API et le streaming passent toujours
// par le réseau (jamais de musique ni de données de compte en cache).

import { build, files, version } from "$service-worker";

const sw = self as unknown as ServiceWorkerGlobalScope;
const CACHE = `rustmusic-${version}`;
const ASSETS = [...build, ...files];

sw.addEventListener("install", (event) => {
    event.waitUntil(caches.open(CACHE).then((cache) => cache.addAll(ASSETS)));
});

sw.addEventListener("activate", (event) => {
    event.waitUntil(caches.keys().then((keys) => Promise.all(keys.filter((key) => key !== CACHE).map((key) => caches.delete(key)))));
});

sw.addEventListener("fetch", (event) => {
    const url = new URL(event.request.url);
    if (event.request.method !== "GET" || url.origin !== sw.location.origin || !ASSETS.includes(url.pathname)) return;
    event.respondWith(caches.match(url.pathname).then((cached) => cached ?? fetch(event.request)));
});
