import { writable } from "svelte/store";

import { sendJson } from "$lib/api/json";
import { listenDuration } from "$lib/utils/date";
import type { TrackListRow } from "$lib/types/response/library";

/** D'où vient un mix : un tirage de la bibliothèque, ou un mix créé (playlist auto « mix »). */
export type SourceMix =
    | { kind: "genre"; genre: string }
    | { kind: "decennie"; decennie: number }
    | { kind: "oublies" }
    | { kind: "hires" }
    | { playlistId: number };

export const TAILLE_MIX = 50;

// Un mix « du jour » ne se retire pas à chaque retour : l'accueil et la page Mix
// montrent le même tirage jusqu'au lendemain (ou jusqu'à « Nouveau tirage »).
const cache = new Map<string, Promise<TrackListRow[]>>();

/** Change à chaque nouveau tirage : les cartes concernées se rechargent. */
export const generationMix = writable(0);

const today = () => new Date().toDateString();

/** L'adresse du tirage : GET /api/libraries/{id}/mix, ou les morceaux du mix créé. */
function mixUrl(libraryId: number, source: SourceMix): string {
    if ("playlistId" in source) return `/api/playlists/${source.playlistId}/tracks`;
    const query = new URLSearchParams({ kind: source.kind, limit: String(TAILLE_MIX) });
    if (source.kind === "genre") query.set("genre", source.genre);
    if (source.kind === "decennie") query.set("decade", String(source.decennie));
    return `/api/libraries/${libraryId}/mix?${query}`;
}

export function draw(libraryId: number, cle: string, source: SourceMix): Promise<TrackListRow[]> {
    const day = today();
    // Les tirages d'hier ne resserviront plus.
    for (const k of [...cache.keys()]) if (!k.endsWith(`|${day}`)) cache.delete(k);
    const k = `${libraryId}|${cle}|${day}`;
    let tirage = cache.get(k);
    if (!tirage) {
        tirage = sendJson<TrackListRow[]>(mixUrl(libraryId, source)).then(({ result }) => result?.data ?? []);
        cache.set(k, tirage);
    }
    return tirage;
}

/** Oublie le tirage d'un mix dans toutes les bibliothèques (ses règles ont changé). */
export function forget(cle: string) {
    for (const k of [...cache.keys()]) if (k.split("|")[1] === cle) cache.delete(k);
    generationMix.update((n) => n + 1);
}

/** Nouveau tirage : d'un mix (`cle`), ou de tous ceux de la bibliothèque. */
export function renew(libraryId: number, cle?: string) {
    const prefix = cle ? `${libraryId}|${cle}|` : `${libraryId}|`;
    for (const k of [...cache.keys()]) if (k.startsWith(prefix)) cache.delete(k);
    generationMix.update((n) => n + 1);
}

export type Apercu = { pochettes: string[]; description: string; meta: string };

/** Quatre pochettes, les artistes phares, le nombre de titres et la durée. */
export function preview(list: TrackListRow[], t: (key: string, params?: Record<string, string | number>) => string): Apercu {
    const pochettes = [...new Set(list.map((p) => p.thumbnail_path).filter(Boolean) as string[])].slice(0, 4);

    const byArtist = new Map<string, number>();
    for (const p of list) if (p.artist) byArtist.set(p.artist, (byArtist.get(p.artist) ?? 0) + 1);
    const head = [...byArtist.entries()].sort((a, b) => b[1] - a[1]).map(([a]) => a);
    const names = head.slice(0, 3).join(", ");
    const description = head.length > 3 ? t("home.mix_artists_more", { a: names }) : names;

    const seconds = list.reduce((s, p) => s + (p.duration ?? 0), 0);
    const meta = t("home.mix_meta", { n: list.length, d: listenDuration(seconds, t) });

    return { pochettes, description, meta };
}
