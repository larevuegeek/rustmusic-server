import { writable } from "svelte/store";

/** Sections repliables montées sur la page : clé → repliée. */
export const plis = writable<Record<string, boolean>>({});

/** Ordre « tout replier » (`true`) ou « tout déplier » ; `n` relance le même ordre. */
export const toutPlier = writable<{ plier: boolean; n: number } | null>(null);

/** Envoie l'ordre à toutes les sections montées. */
export function plierTout(plier: boolean) {
  toutPlier.update((o) => ({ plier, n: (o?.n ?? 0) + 1 }));
}
