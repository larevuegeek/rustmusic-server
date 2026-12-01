// Découpe d'un tag compositeur (repris de la 0.4, composerSplit.store), comme le
// serveur (service/library/composer.rs) : décisions des artistes multiples, mentions
// écartées, « , ; / ». La configuration vient de GET /api/libraries/composer-split ;
// tant qu'elle manque, les mentions par défaut du serveur s'appliquent.
import { writable } from "svelte/store";
import { sendJson } from "$lib/api/json";

export type ComposerSplitConfig = { junk: string[]; rules: Record<string, string[]> };

// Copie de `composer::JUNK` : la découpe reste juste même sans l'endpoint.
const JUNK_PAR_DEFAUT = [
    "various", "various composers", "various artists", "unknown", "unknown composer", "[unknown]",
    "composer information unavailable", "n/a", "na", "-", "?", "inconnu", "divers", "compositeurs divers",
];

const config = writable<ComposerSplitConfig>({ junk: JUNK_PAR_DEFAUT, rules: {} });
let initialized = false;

/** Chargée au premier usage. */
export function ensureComposerSplit() {
    if (initialized || typeof window === "undefined") return;
    initialized = true;
    sendJson<ComposerSplitConfig>("/api/libraries/composer-split").then(({ result }) => {
        if (result?.valid && result.data) config.set({ junk: result.data.junk ?? JUNK_PAR_DEFAUT, rules: result.data.rules ?? {} });
    });
}

export const composerSplit = { subscribe: config.subscribe };

export function splitComposer(raw: string | null | undefined, c: ComposerSplitConfig): string[] {
    const nom = (raw ?? "").trim();
    const isJunk = (n: string) => c.junk.includes(n.toLowerCase());
    if (!nom || isJunk(nom)) return [];
    const regle = c.rules[nom.toLowerCase()];
    if (regle) return regle;
    const vus = new Set<string>();
    return nom
        .split(/[,;/\0]/)
        .map((n) => n.trim())
        .filter((n) => n && !isJunk(n) && !vus.has(n.toLowerCase()) && vus.add(n.toLowerCase()));
}

/** L'adresse de la page d'un compositeur. */
export const composerHref = (libraryId: number, name: string) => `/library/${libraryId}/composers/${encodeURIComponent(name)}`;
