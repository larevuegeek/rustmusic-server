import { get, writable } from "svelte/store";

import { sendJson } from "$lib/api/json";
import { toastFailure } from "$lib/api/notify";
import { player } from "$lib/stores/player/player.store";

// Les titres aimés du profil, par chemin : un cœur se lit en O(1) partout
// (hero, récents, menus). Le lecteur garde son propre drapeau `favorite` sur
// la file : on le suit pour le morceau en cours, qui fait foi.

type LikedState = { paths: Set<string> };

const writer = writable<LikedState>({ paths: new Set() });

function setLiked(path: string, on: boolean) {
    // Rien à changer : pas de nouvel état (le lecteur nous appelle à chaque seconde jouée)
    const current = get(writer).paths;
    if (current.has(path) === on) return;
    const paths = new Set(current);
    if (on) paths.add(path);
    else paths.delete(path);
    writer.set({ paths });
}

// Un cœur basculé depuis la barre du lecteur se voit aussi sur l'accueil. On ne
// suit que la bascule du morceau en cours : une ligne de file lue avant un « J'aime »
// donné ailleurs porterait un drapeau périmé.
let seen: { path: string; favorite: boolean } | null = null;
player.subscribe((s) => {
    const track = s.queue[s.index];
    if (track && seen?.path === track.path && seen.favorite !== track.favorite) setLiked(track.path, track.favorite);
    seen = track ? { path: track.path, favorite: track.favorite } : null;
});

/** Charge les titres aimés du profil. */
async function load(fetchFn: typeof fetch = fetch) {
    const { result } = await sendJson<{ path: string }[]>("/api/playlists/liked", "GET", undefined, fetchFn);
    if (result?.valid) writer.set({ paths: new Set((result.data ?? []).map((r) => r.path)) });
}

/** Aime ou n'aime plus un morceau. */
async function toggle(path: string) {
    const on = !get(writer).paths.has(path);

    // Morceau en cours : le lecteur s'en charge, pour que son cœur suive.
    const s = get(player);
    const current = s.queue[s.index];
    if (current?.path === path && current.favorite !== on) {
        await player.toggleLike(current);
        return;
    }

    setLiked(path, on);
    const outcome = await sendJson(on ? "/api/playlists/liked" : "/api/playlists/liked/remove", "POST", { path });
    if (!toastFailure(outcome)) setLiked(path, !on);
}

export const liked = {
    subscribe: writer.subscribe,
    load,
    toggle,
};
