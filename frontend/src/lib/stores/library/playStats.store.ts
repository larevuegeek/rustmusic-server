import { writable } from "svelte/store";

import { sendJson } from "$lib/api/json";
import { player } from "$lib/stores/player/player.store";
import { locateOne } from "$lib/utils/trackLocation";
import type { TrackDetailRow } from "$lib/types/response/library";

// Compteurs d'écoutes à jour, par chemin (repris de la 0.4, playStats.store) : les
// listes déjà ouvertes s'en servent sans rechargement. La 0.4 les recevait du moteur ;
// ici, le lecteur signale l'écoute au serveur (POST /api/libraries/played) à la fin du
// morceau, et on relit la fiche du morceau quitté : valeurs absolues, rien n'est
// compté deux fois quand la page recharge ses données.

export type PlayStats = { play_count: number; last_played_at: string | null };

const stats = writable<Map<string, PlayStats>>(new Map());

export const playStats = {
    subscribe: stats.subscribe,
    set(path: string, s: PlayStats) {
        stats.update((m) => new Map(m).set(path, s));
    },
};

/** Le morceau avec son compteur le plus récent, s'il a été écouté depuis le chargement de la page. */
export function withPlayStats<T extends { path?: string | null; play_count?: number | null; last_played_at?: string | null }>(
    track: T,
    map: Map<string, PlayStats>,
): T {
    const s = track.path ? map.get(track.path) : undefined;
    return s ? { ...track, play_count: s.play_count, last_played_at: s.last_played_at } : track;
}

/** Relit le compteur d'un morceau (sa bibliothèque d'abord : la file en mélange plusieurs). */
async function refresh(path: string) {
    const place = await locateOne(path);
    if (!place) return;
    const { result } = await sendJson<TrackDetailRow>(`/api/libraries/${place.library_id}/tracks/${place.library_track_id}`);
    const t = result?.data;
    if (t) playStats.set(path, { play_count: t.play_count, last_played_at: t.last_played_at });
}

let suivi = false;

/** Suit le lecteur : le morceau quitté (suivant, fin de file) a peut-être été compté. */
export function watchPlayStats() {
    if (suivi || typeof window === "undefined") return;
    suivi = true;
    let precedent: { path: string; playing: boolean } | null = null;
    player.subscribe((s) => {
        const courant = s.media ? null : (s.queue[s.index] ?? null);
        const avant = precedent;
        precedent = courant ? { path: courant.path, playing: s.playing } : null;
        if (!avant) return;
        // Changement de morceau, ou arrêt (fin de file, pause) : le serveur vient peut-être de compter
        // l'écoute. Relire pour rien coûte une requête, rater un compteur se verrait.
        const quitte = avant.path !== courant?.path || (avant.playing && !s.playing);
        if (quitte) setTimeout(() => void refresh(avant.path), 1500);
    });
}
