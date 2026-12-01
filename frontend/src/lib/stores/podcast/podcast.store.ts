// Abonnements aux podcasts du profil : la ligne « Podcasts » de la barre latérale
// (nouveaux épisodes, pochettes) et les émissions épinglées, une ligne chacune.
// Les actions de la 0.4 (annuaire, abonnement, favori…) passent par ici pour
// que la barre latérale et les pages restent d'accord.

import { get, writable } from "svelte/store";

import { sendJson } from "$lib/api/json";
import type { DirectoryPodcast, LatestEpisode, Podcast, PodcastPreview } from "$lib/types/response/online";

type PodcastState = { podcasts: Podcast[]; loaded: boolean };

const writer = writable<PodcastState>({ podcasts: [], loaded: false });

/** Un appel qui doit réussir : sinon l'erreur (message du serveur ou du réseau) remonte au toast. */
export async function call<T>(url: string, method: "GET" | "POST" | "PUT" | "DELETE" = "GET", body?: unknown): Promise<T> {
    const { result, error } = await sendJson<T>(url, method, body);
    if (error) throw new Error(error);
    if (!result?.valid) throw new Error(Object.values(result?.errors ?? {})[0] ?? "");
    return result.data as T;
}

/** Remplace un podcast dans la liste après une action sur lui. */
async function reloadOne(id: number): Promise<Podcast | null> {
    const { result } = await sendJson<Podcast | null>(`/api/podcasts/${id}`);
    const p = result?.valid ? (result.data ?? null) : null;
    writer.update((s) => ({
        ...s,
        podcasts: p ? s.podcasts.map((x) => (x.id === id ? p : x)) : s.podcasts.filter((x) => x.id !== id),
    }));
    return p;
}

const patch = (id: number, values: Partial<Podcast>) =>
    writer.update((s) => ({ ...s, podcasts: s.podcasts.map((p) => (p.id === id ? { ...p, ...values } : p)) }));

export const podcastStore = {
    subscribe: writer.subscribe,

    async refresh() {
        const { result } = await sendJson<Podcast[]>("/api/podcasts");
        writer.set({ podcasts: result?.data ?? [], loaded: true });
    },

    reloadOne,

    search: (term: string, country: string) =>
        call<DirectoryPodcast[]>(`/api/podcasts/search?term=${encodeURIComponent(term)}&country=${encodeURIComponent(country.toLowerCase())}`),

    /** Les plus écoutés du moment ; `genre` : catégorie Apple. */
    top: (country: string, genre: number | null) =>
        call<DirectoryPodcast[]>(`/api/podcasts/top?country=${encodeURIComponent(country.toLowerCase())}${genre != null ? `&genre=${genre}` : ""}`),

    /** Épisodes à écouter du profil : commencés, puis nouveaux. */
    latest: (limit = 20) => call<LatestEpisode[]>(`/api/podcasts/latest?limit=${limit}`),

    preview: (url: string) => call<PodcastPreview>("/api/podcasts/preview", "POST", { url }),

    /** Abonne le profil ; renvoie le podcast (déjà suivi : le même). */
    async follow(url: string): Promise<Podcast> {
        const p = await call<Podcast>("/api/podcasts", "POST", { url });
        writer.update((s) => ({ ...s, podcasts: [p, ...s.podcasts.filter((x) => x.id !== p.id)] }));
        return p;
    },

    async unfollow(id: number) {
        await call(`/api/podcasts/${id}`, "DELETE");
        writer.update((s) => ({ ...s, podcasts: s.podcasts.filter((x) => x.id !== id) }));
    },

    /** Favori : épinglé dans la barre latérale et en tête de « Mes podcasts ». */
    async setPinned(id: number, pinned: boolean) {
        patch(id, { pinned });
        try {
            await call(`/api/podcasts/${id}/pinned`, "PUT", { on: pinned });
        } catch (e) {
            patch(id, { pinned: !pinned });
            throw e;
        }
    },

    /** Téléchargement automatique des nouveaux épisodes de ce podcast. */
    async setAutoDownload(id: number, on: boolean) {
        await call(`/api/podcasts/${id}/auto-download`, "PUT", { on });
        patch(id, { auto_download: on });
    },

    /** Relit un flux ; renvoie le nombre d'épisodes parus. */
    async refreshOne(id: number): Promise<number> {
        const added = await call<number>(`/api/podcasts/${id}/refresh`, "POST");
        await reloadOne(id);
        return added;
    },

    /** Relit tous les flux du profil. */
    async refreshAll(): Promise<number> {
        const added = await call<number>("/api/podcasts/refresh", "POST");
        await podcastStore.refresh();
        return added;
    },

    get: () => get(writer),
};
