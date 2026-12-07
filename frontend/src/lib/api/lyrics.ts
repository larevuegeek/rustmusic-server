// Paroles trouvées sur LRCLIB, enregistrées à côté du fichier audio (.lrc, .lyricsfile.yaml).
import { sendJson } from "$lib/api/json";
import { settingsStore } from "$lib/stores/settings/settings.store";

export type LyricsSaved = { written: string[]; error: string | null };

/** Écrit les paroles au format choisi dans les réglages ; un fichier déjà là n'est jamais remplacé. */
export async function saveLyrics(path: string): Promise<LyricsSaved> {
    const format = settingsStore.get("lyrics_save_format") || "lrc";
    const { result, error } = await sendJson<string[]>("/api/tags/lyrics/save", "POST", { path, format });
    if (!result?.valid) return { written: [], error: error ?? String(Object.values(result?.errors ?? {})[0] ?? "") };
    return { written: result.data ?? [], error: null };
}

/** Enregistrement d'office, si le profil l'a demandé : seulement des paroles venues de LRCLIB. */
export async function autosaveLyrics(path: string, source: string | undefined): Promise<LyricsSaved | null> {
    if (source !== "lrclib" || settingsStore.get("lyrics_autosave") !== "true") return null;
    return saveLyrics(path);
}
