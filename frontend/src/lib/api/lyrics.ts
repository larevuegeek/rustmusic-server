// Paroles trouvées sur LRCLIB, enregistrées à côté du fichier audio (.lrc, .lyricsfile.yaml).
import { sendJson } from "$lib/api/json";
import { settingsStore } from "$lib/stores/settings/settings.store";
import type { Lyrics } from "$lib/types/response/tags";

export type LyricsSaved = { written: string[]; error: string | null };

/** Écrit les paroles au format choisi dans les réglages (ou celui donné) ; un fichier déjà là n'est jamais remplacé. */
export async function saveLyrics(path: string, format?: string): Promise<LyricsSaved> {
    format ||= settingsStore.get("lyrics_save_format") || "lrc";
    const { result, error } = await sendJson<string[]>("/api/tags/lyrics/save", "POST", { path, format });
    if (!result?.valid) return { written: [], error: error ?? String(Object.values(result?.errors ?? {})[0] ?? "") };
    return { written: result.data ?? [], error: null };
}

/**
 * Enregistrement d'office, si le profil l'a demandé : des paroles venues de LRCLIB, ou
 * les mots de LRCLIB posés sur des paroles du fichier (#70), si le format garde les mots.
 */
export async function autosaveLyrics(path: string, lyrics: Lyrics | null): Promise<LyricsSaved | null> {
    if (!lyrics || settingsStore.get("lyrics_autosave") !== "true") return null;
    if (lyrics.source === "lrclib") return saveLyrics(path);
    if (lyrics.words_online && settingsStore.get("lyrics_save_format") !== "lrc") return saveLyrics(path);
    return null;
}

/** Mot à mot de LRCLIB pour des paroles du fichier qui n'en ont pas : cherché une fois par morceau. */
export async function lookupWords(path: string): Promise<Lyrics | null> {
    const { result } = await sendJson<Lyrics | null>("/api/tags/lyrics/words", "POST", { path });
    return result?.valid ? (result.data ?? null) : null;
}

/** Paroles à montrer : sans horodatage, elles ne comptent pas si le profil ne veut que des paroles synchronisées. */
export function shownLyrics(lyrics: Lyrics | null): Lyrics | null {
    if (!lyrics || settingsStore.get("lyrics_synced_only") !== "true") return lyrics;
    return lyrics.synced || lyrics.word_lines?.length ? lyrics : null;
}
