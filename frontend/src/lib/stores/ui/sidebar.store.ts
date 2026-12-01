// Barre latérale sur mobile : tiroir ouvert par le burger de l'en-tête,
// refermé à chaque navigation. Toujours visible à partir de `md`.

import { writable } from "svelte/store";

export const sidebarOpen = writable(false);
