import { get } from "svelte/store";
import { goto, invalidateAll } from "$app/navigation";

import { sendJson } from "$lib/api/json";
import { t, lang } from "$lib/i18n/i18n";
import { player } from "$lib/stores/player/player.store";
import { renew, forget, draw, type SourceMix } from "$lib/stores/mix/mix.store";
import { toggleTracksGroup } from "$lib/utils/selectionGroups";
import { toasts } from "$lib/stores/ui/popin/toast/toast.store";
import type { ActionMix } from "$lib/components/mix/MixCard.svelte";
import type { SpecMix } from "$lib/config/mixes";
import type { TrackListRow } from "$lib/types/response/library";
import type { Playlist } from "$lib/types/response/playlist";

/** Le menu d'un mix : nouveau tirage, le garder ; et pour un mix créé, le modifier ou le supprimer. */
export function actionsMix(spec: SpecMix, libraryId: number): ActionMix[] {
    const tr = get(t);
    const actions: ActionMix[] = [
        { icone: "material-symbols:refresh-rounded", libelle: tr("mix_view.redraw"), agir: () => renew(libraryId, spec.cle) },
        { icone: "material-symbols:playlist-add-rounded", libelle: tr("mix_view.keep"), agir: (liste) => saveMix(spec, liste) },
    ];
    const p = spec.playlist;
    if (p) {
        actions.push(
            // L'éditeur de règles du serveur est une page, pas une popin comme dans la 0.4
            { icone: "material-symbols:tune-rounded", libelle: tr("mix_view.edit"), agir: () => goto(`/playlist/smart/${p.id}`) },
            { icone: "material-symbols:delete-outline-rounded", libelle: tr("mix_view.delete"), danger: true, agir: () => deleteMix(spec.cle, p) },
        );
    }
    return actions;
}

/** Un mix se lit dans l'ordre du tirage, déjà mélangé par le serveur. */
export function playMix(liste: TrackListRow[], libraryId: number) {
    if (liste.length) player.playList(liste, 0, libraryId);
}

/** Fige le tirage du jour dans une vraie playlist. */
async function saveMix(spec: SpecMix, liste: TrackListRow[]) {
    if (!liste.length) return;
    const tr = get(t);
    const date = new Date().toLocaleDateString(get(lang), { day: "numeric", month: "short" });
    const nom = tr("mix_view.keep_name", { name: spec.nom, date });

    const { result, error } = await sendJson<Playlist>("/api/playlists", "POST", {
        name: nom,
        color: spec.playlist?.color ?? "#22c55e",
    });
    if (!result?.valid || !result.data) {
        toasts.push({ type: "error", title: tr("mix_view.keep"), message: error ?? Object.values(result?.errors ?? {})[0] ?? "" });
        return;
    }

    // Un par un, comme la 0.4 : un doublon ou un fichier disparu n'arrête pas les autres
    let n = 0;
    for (const piste of liste) {
        const added = await sendJson(`/api/playlists/${result.data.id}/tracks`, "POST", { track_id: piste.id });
        if (added.result?.valid) n++;
    }
    await invalidateAll();
    toasts.push({ type: "success", title: tr("mix_view.keep"), message: tr("mix_view.kept", { n, name: nom }) });
}

async function deleteMix(cle: string, playlist: Playlist) {
    const { result, error } = await sendJson(`/api/playlists/${playlist.id}`, "DELETE");
    if (!result?.valid) {
        toasts.push({ type: "error", title: playlist.name, message: error ?? "" });
        return;
    }
    forget(cle);
    await invalidateAll();
    toasts.push({ type: "success", title: playlist.name, message: get(t)("mix_view.deleted") });
}

/** Clé de sélection d'un mix : il apporte les titres de son tirage du jour. */
export function mixGroupKey(libraryId: number, cle: string): string {
    return `mix:${libraryId}:${cle}`;
}

/** Coche ou décoche un mix : ses titres sont ceux du tirage affiché (même cache). */
export function toggleMixSelection(libraryId: number, cle: string, source: SourceMix): Promise<void> {
    return toggleTracksGroup(mixGroupKey(libraryId, cle), () => draw(libraryId, cle, source));
}
