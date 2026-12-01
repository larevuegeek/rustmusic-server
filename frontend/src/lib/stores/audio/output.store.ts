// Sortie de la lecture : cet onglet, la carte son du serveur, ou un appareil du
// réseau (UPnP/DLNA, AirPlay) piloté par le serveur. Le menu Sortie du lecteur
// et la pastille « Réseau » de sa ligne d'état (comme la 0.4) s'en servent.

import { get, writable } from "svelte/store";

import { sendJson } from "$lib/api/json";
import { sendOrToast, toastFailure } from "$lib/api/notify";
import { player } from "$lib/stores/player/player.store";
import { serverPanel } from "$lib/stores/ui/panels.store";

export type NetworkRenderer = { id: string; name: string; manufacturer: string; model: string; ip: string; kind: "upnp" | "airplay" };
export type NetworkFamilies = { upnp: boolean; airplay: boolean; amp: boolean };
export type DlnaStatus = { running: boolean; url: string | null };

/** Où part le son : `browser` (cet onglet), `local` (carte son du serveur), `network` (appareil choisi). */
export type OutputTarget = "browser" | "local" | "network";

type OutputState = {
    target: OutputTarget;
    families: NetworkFamilies | null;
    renderers: NetworkRenderer[];
    /** L'appareil réseau retenu par le serveur (GET /api/network). */
    selected: NetworkRenderer | null;
    searching: boolean;
    searched: boolean;
    /** Partage DLNA du serveur ; `null` : inconnu (réservé aux administrateurs). */
    dlna: DlnaStatus | null;
};

const writer = writable<OutputState>({
    target: "browser",
    families: null,
    renderers: [],
    selected: null,
    searching: false,
    searched: false,
    dlna: null,
});

type NetworkStatus = { player: { device: NetworkRenderer | null } };
type DlnaView = { status: { running: boolean; url: string | null } };

/** Les morceaux à partir du titre en cours : ce que la sortie choisie reprend. */
function remainingTrackIds(): string[] {
    const s = get(player);
    if (s.media || s.index < 0) return [];
    return s.queue.slice(s.index).map((t) => t.id);
}

export const outputStore = {
    subscribe: writer.subscribe,

    /** État du réseau ; le partage DLNA seulement pour un administrateur. */
    async init(isAdmin: boolean) {
        const [families, status, dlna] = await Promise.all([
            sendJson<NetworkFamilies>("/api/network/settings"),
            sendJson<NetworkStatus>("/api/network"),
            isAdmin ? sendJson<DlnaView>("/api/admin/dlna") : Promise.resolve(null),
        ]);
        writer.update((s) => ({
            ...s,
            families: families.result?.data ?? null,
            selected: status.result?.data?.player.device ?? null,
            dlna: dlna?.result?.data ? { running: dlna.result.data.status.running, url: dlna.result.data.status.url } : null,
        }));
    },

    /** Recherche des lecteurs du réseau (~3 s côté serveur). */
    async discover() {
        writer.update((s) => ({ ...s, searching: true }));
        const { result } = await sendJson<NetworkRenderer[]>("/api/network/devices");
        writer.update((s) => ({ ...s, searching: false, searched: true, renderers: result?.data ?? s.renderers }));
    },

    /** Le son revient dans cet onglet ; la sortie distante s'arrête. */
    async useBrowser() {
        const target = get(writer).target;
        writer.update((s) => ({ ...s, target: "browser" }));
        if (target === "local") await sendJson("/api/local/stop", "POST");
        if (target === "network") await sendJson("/api/network/stop", "POST");
    },

    /** La carte son du serveur reprend la file à partir du titre en cours. */
    async useServer() {
        const ids = remainingTrackIds();
        if (ids.length === 0) return false;
        const outcome = await sendJson("/api/local/play", "POST", { track_ids: ids });
        if (!toastFailure(outcome)) return false;
        if (get(player).playing) player.toggle();
        writer.update((s) => ({ ...s, target: "local" }));
        serverPanel.set("local");
        return true;
    },

    /** L'appareil `id` devient la sortie et reprend la file à partir du titre en cours. */
    async useRenderer(renderer: NetworkRenderer) {
        const outcome = await sendJson<NetworkStatus>("/api/network/device", "PUT", { id: renderer.id });
        if (!toastFailure(outcome)) return false;
        const result = outcome.result;
        writer.update((s) => ({ ...s, selected: result?.data?.player.device ?? renderer }));
        const ids = remainingTrackIds();
        if (ids.length > 0) {
            await sendOrToast("/api/network/play", "POST", { track_ids: ids });
            if (get(player).playing) player.toggle();
        }
        writer.update((s) => ({ ...s, target: "network" }));
        serverPanel.set("network");
        return true;
    },

    /** Lecteurs UPnP, AirPlay, télécommande d'ampli : réglage du serveur. */
    async setFamily(key: keyof NetworkFamilies, on: boolean) {
        const families = get(writer).families;
        if (!families) return;
        const next = { ...families, [key]: on };
        writer.update((s) => ({ ...s, families: next }));
        const outcome = await sendJson("/api/network/settings", "PUT", next);
        if (!toastFailure(outcome)) writer.update((s) => ({ ...s, families }));
    },

    /** Partage DLNA de la bibliothèque : démarré ou arrêté (administrateurs). */
    async toggleDlna() {
        const running = get(writer).dlna?.running ?? false;
        const outcome = await sendJson<DlnaView>(running ? "/api/admin/dlna/stop" : "/api/admin/dlna/start", "POST");
        toastFailure(outcome);
        const status = outcome.result?.data?.status;
        if (status) writer.update((s) => ({ ...s, dlna: { running: status.running, url: status.url } }));
    },
};
