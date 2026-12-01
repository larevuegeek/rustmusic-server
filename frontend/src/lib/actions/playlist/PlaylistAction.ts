import { get } from "svelte/store";
import { invalidateAll } from "$app/navigation";

import { t, lang } from "$lib/i18n/i18n";
import { apiFetch } from "$lib/api/http";
import { sendJson } from "$lib/api/json";
import { sendOrToast } from "$lib/api/notify";
import { couverturesPlaylists } from "$lib/stores/playlist/covers.store";
import { toasts } from "$lib/stores/ui/popin/toast/toast.store";
import type { TrackListRow } from "$lib/types/response/library";
import type { Playlist } from "$lib/types/response/playlist";

// Les actions sur une playlist (repris du playlistStore de la 0.4). Le serveur
// garde la liste : après chaque changement, le layout la relit (barre latérale,
// accueil, page « Playlists ») et les mosaïques suivent.

/** Les playlists ont changé : tout ce qui les affiche se relit. */
export async function refreshPlaylists() {
    await Promise.all([invalidateAll(), couverturesPlaylists.refresh()]);
}

/** Ce que renvoie le serveur après une passe d'export automatique (miroir de ExportReport). */
type ExportReport = { no_dir: boolean; playlists: number; written: number; tracks: number; absolute: number; skipped: number; errors: string[] };

/** Les morceaux d'une playlist (règles évaluées pour une intelligente). */
export async function playlistTracks(id: number): Promise<TrackListRow[]> {
    return (await sendJson<TrackListRow[]>(`/api/playlists/${id}/tracks`)).result?.data ?? [];
}

export async function setPinned(id: number, pinned: boolean) {
    await sendOrToast(`/api/playlists/${id}/pinned`, "PUT", { pinned });
    await refreshPlaylists();
}

/** Supprime la playlist ; rend vrai si le serveur l'a fait. */
export async function removePlaylist(playlist: Playlist): Promise<boolean> {
    const { result, error } = await sendJson(`/api/playlists/${playlist.id}`, "DELETE");
    if (!result?.valid) {
        toasts.push({ type: "error", title: get(t)("notify.error"), message: error ?? Object.values(result?.errors ?? {})[0] ?? "" });
        return false;
    }
    await refreshPlaylists();
    toasts.push({ type: "success", title: playlist.name, message: get(t)("playlist.deleted") });
    return true;
}

/**
 * Export automatique : le serveur écrit la playlist en .m3u8 dans le dossier
 * choisi par l'administrateur (Réglages › Export). Rend vrai si c'est fait.
 */
export async function setAutoExport(playlist: Playlist, enabled: boolean): Promise<boolean> {
    const tr = get(t);
    const { result, error } = await sendJson<ExportReport>(`/api/playlists/${playlist.id}/auto-export`, "PUT", { enabled });
    if (!result?.valid || !result.data) {
        toasts.push({ type: "error", title: tr("playlist_export.title"), message: error ?? Object.values(result?.errors ?? {})[0] ?? "" });
        return false;
    }
    await refreshPlaylists();
    const report = result.data;
    if (enabled && report.no_dir) {
        // Le dossier se règle côté serveur : la playlist reste marquée, l'export partira dès qu'il existe
        toasts.push({ type: "warning", title: tr("playlist_export.title"), message: tr("server.playlist_export_no_dir") });
    } else if (report.errors.length) {
        toasts.push({ type: "error", title: tr("playlist_export.title"), message: report.errors.join(" · ") });
    } else {
        toasts.push({ type: "success", title: playlist.name, message: tr(enabled ? "playlist_export.enabled" : "playlist_export.disabled") });
    }
    return true;
}

/** Télécharge la playlist en .m3u (via apiFetch : le profil actif part avec). */
export async function exportM3u(playlist: Pick<Playlist, "id" | "name">) {
    const tr = get(t);
    const res = await apiFetch(`/api/playlists/${playlist.id}/m3u`);
    if (!res.ok) {
        toasts.push({ type: "error", title: tr("playlist.export_m3u"), message: tr("msg.le_serveur_ne_repond_pas_reessayez_dans") });
        return;
    }
    const url = URL.createObjectURL(await res.blob());
    const nom = playlist.name.replace(/[\\/:*?"<>|]/g, "_");
    const link = Object.assign(document.createElement("a"), { href: url, download: `${nom}.m3u` });
    link.click();
    URL.revokeObjectURL(url);
    toasts.push({ type: "success", title: playlist.name, message: tr("server.playlist_m3u_downloaded") });
}

/** Ce que le serveur rend pour un .m3u importé (miroir de M3uImport). */
type M3uImport = { name: string; playlist_id: number; added: number; missing: number };

/**
 * Listes .m3u / .m3u8 d'un autre lecteur : une playlist chacune. Le serveur les
 * reçoit une par une et retrouve leurs morceaux dans les bibliothèques du profil.
 */
export async function importM3u(files: File[]) {
    const tr = get(t);
    const fmt = (n: number) => n.toLocaleString(get(lang));
    for (const file of files) {
        const body = new FormData();
        body.append("file", file, file.name);
        const { result, error } = await sendJson<M3uImport[]>("/api/playlists/m3u", "POST", body);
        const r = result?.valid ? result.data?.[0] : null;
        if (!r) {
            toasts.push({ type: "error", title: file.name, message: error ?? Object.values(result?.errors ?? {})[0] ?? tr("forms.error_generic") });
            continue;
        }
        const message =
            tr("playlists_view.import_m3u_done").replace("{n}", fmt(r.added)) +
            (r.missing ? " · " + tr("playlists_view.import_m3u_missing").replace("{n}", fmt(r.missing)) : "");
        toasts.push({ type: r.added ? "success" : "error", title: r.name, message });
    }
    await refreshPlaylists();
}
