// Radios favorites et récentes du profil : la ligne « Radios » de la barre
// latérale, l'étoile et la précédente / suivante du lecteur en mode radio,
// et les actions de la page Radios (annuaire, flux, nom, ordre).

import { writable } from "svelte/store";

import { sendJson } from "$lib/api/json";
import { sendOrToast } from "$lib/api/notify";
import { call } from "$lib/stores/podcast/podcast.store";
import type { RadioStation, SavedRadio, StreamVariant } from "$lib/types/response/online";

type RadioState = { radios: SavedRadio[]; recent: SavedRadio[]; loaded: boolean };

const writer = writable<RadioState>({ radios: [], recent: [], loaded: false });

const query = (params: Record<string, string | null | undefined>) =>
    Object.entries(params)
        .filter(([, v]) => v != null && v !== "")
        .map(([k, v]) => `${k}=${encodeURIComponent(v as string)}`)
        .join("&");

export const radioStore = {
    subscribe: writer.subscribe,

    async refresh() {
        const [radios, recent] = await Promise.all([sendJson<SavedRadio[]>("/api/radios"), sendJson<SavedRadio[]>("/api/radios/recent")]);
        writer.set({ radios: radios.result?.data ?? [], recent: recent.result?.data ?? [], loaded: true });
    },

    async add(station: RadioStation) {
        await sendOrToast("/api/radios", "POST", { station });
        await radioStore.refresh();
    },

    async remove(id: number) {
        await sendOrToast(`/api/radios/${id}`, "DELETE");
        await radioStore.refresh();
    },

    search: (term: string, country: string | null = null, tag: string | null = null) =>
        call<RadioStation[]>(`/api/radios/search?${query({ term, country, tag })}`),

    /** Les plus écoutées d'un pays ; `tag` : un genre. */
    top: (country: string, tag: string | null) => call<RadioStation[]>(`/api/radios/top?${query({ country, tag })}`),

    /** Décrit une adresse collée (flux, .m3u, .pls). */
    resolve: (url: string) => call<RadioStation>("/api/radios/resolve", "POST", { url }),

    /** Les versions du flux d'une station, d'après l'annuaire. */
    variants: (name: string, country: string | null) => call<StreamVariant[]>(`/api/radios/variants?${query({ name, country })}`),

    /** La favorite passe à une autre version de son flux. */
    async setStream(id: number, variant: StreamVariant) {
        await call(`/api/radios/${id}/stream`, "PUT", { variant });
        writer.update((s) => ({ ...s, radios: s.radios.map((x) => (x.id === id ? { ...x, ...variant } : x)) }));
    },

    async rename(id: number, name: string) {
        await call(`/api/radios/${id}`, "PUT", { name: name.trim() });
        writer.update((s) => ({ ...s, radios: s.radios.map((x) => (x.id === id ? { ...x, name: name.trim() } : x)) }));
    },

    /** Nouvel ordre des favorites : affiché tout de suite, puis enregistré. */
    async reorder(ids: number[]) {
        writer.update((s) => ({ ...s, radios: ids.map((id) => s.radios.find((x) => x.id === id)).filter((x): x is SavedRadio => !!x) }));
        await call("/api/radios/order", "PUT", { ids });
    },
};

/** La favorite d'une station (même fiche, même flux, sinon même nom). */
export function findFavorite(radios: SavedRadio[], station: Pick<RadioStation, "stream_url" | "name"> & { uuid?: string | null } | null | undefined): SavedRadio | null {
    if (!station) return null;
    return (
        radios.find((r) => (station.uuid && r.uuid === station.uuid) || r.stream_url === station.stream_url) ??
        radios.find((r) => r.name === station.name) ??
        null
    );
}
