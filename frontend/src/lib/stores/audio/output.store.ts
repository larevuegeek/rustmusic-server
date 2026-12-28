// Sortie de la lecture : cet onglet, la carte son du serveur, ou un appareil du
// réseau (UPnP/DLNA, AirPlay) piloté par le serveur. Le menu Sortie du lecteur
// et la pastille « Réseau » de sa ligne d'état (comme la 0.4) s'en servent.

import { get, writable } from "svelte/store";

import { askAirplayCode } from "#lib/actions/airplay/AirplayPairingAction.ts";
import { sendJson, type JsonOutcome } from "#lib/api/json.ts";
import { failureOf, toastFailure } from "#lib/api/notify.ts";
import { player } from "#lib/stores/player/player.store.ts";
import { serverPanel } from "#lib/stores/ui/panels.store.ts";

export type NetworkRenderer = { id: string; name: string; manufacturer: string; model: string; ip: string; kind: "upnp" | "airplay"; airplay2?: boolean };
/** `airplay2`, à l'essai, est sans effet tant qu'`airplay` est coupé. */
export type NetworkFamilies = { upnp: boolean; airplay: boolean; amp: boolean; airplay2: boolean };
export type DlnaStatus = { running: boolean; url: string | null };

/** Où part le son : `browser` (cet onglet), `local` (carte son du serveur), `network` (appareil choisi). */
export type OutputTarget = "browser" | "local" | "network";

type OutputState = {
    target: OutputTarget;
    families: NetworkFamilies | null;
    renderers: NetworkRenderer[];
    /** L'appareil réseau retenu par le serveur (GET /api/network). */
    selected: NetworkRenderer | null;
    /** Appareils AirPlay 2 associés avec un code. */
    paired: number;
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
    paired: 0,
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

/** « AirPlay 2 » seulement quand l'appareil joue ainsi. */
export function rendererKind(renderer: Pick<NetworkRenderer, "kind" | "airplay2">): string {
    if (renderer.kind !== "airplay") return "UPnP";
    return renderer.airplay2 ? "AirPlay 2" : "AirPlay";
}

/** Le serveur prend l'appareil (`null` : aucun) ; un appareil AirPlay 2 peut d'abord demander un code. `null` : abandon. */
async function putDevice(renderer: NetworkRenderer | null, airplay1 = false): Promise<JsonOutcome<NetworkStatus> | null> {
    const outcome = await sendJson<NetworkStatus>("/api/network/device", "PUT", { id: renderer?.id ?? null, airplay1 });
    if (!renderer || outcome.result?.codes?.device !== "airplay_pairing_required") return outcome;
    const answer = await askAirplayCode(renderer);
    if (answer === "airplay1") return putDevice(renderer, true);
    return answer === "paired" ? sendJson<NetworkStatus>("/api/network") : null;
}

/** La sortie distante qu'on quitte se tait. */
async function stopRemote(target: OutputTarget) {
    if (target === "local") await sendJson("/api/local/stop", "POST");
    if (target === "network") await sendJson("/api/network/stop", "POST");
}

export const outputStore = {
    subscribe: writer.subscribe,

    /** État du réseau ; le partage DLNA seulement pour un administrateur. */
    async init(isAdmin: boolean) {
        const [families, status, dlna] = await Promise.all([
            sendJson<NetworkFamilies & { airplay2_paired?: number }>("/api/network/settings"),
            sendJson<NetworkStatus>("/api/network"),
            isAdmin ? sendJson<DlnaView>("/api/admin/dlna") : Promise.resolve(null),
        ]);
        const settings = families.result?.data;
        writer.update((s) => ({
            ...s,
            families: settings ? { upnp: settings.upnp, airplay: settings.airplay, amp: settings.amp, airplay2: settings.airplay2 ?? false } : null,
            paired: settings?.airplay2_paired ?? 0,
            selected: status.result?.data?.player.device ?? null,
            dlna: dlna?.result?.data ? { running: dlna.result.data.status.running, url: dlna.result.data.status.url } : null,
        }));
    },

    /** Recherche des lecteurs du réseau (~3 s côté serveur). */
    async discover() {
        writer.update((s) => ({ ...s, searching: true }));
        const outcome = await sendJson<NetworkRenderer[]>("/api/network/devices");
        toastFailure(outcome);
        writer.update((s) => ({ ...s, searching: false, searched: true, renderers: outcome.result?.data ?? s.renderers }));
    },

    /** Le son revient dans cet onglet ; la sortie distante s'arrête. */
    async useBrowser() {
        const previous = get(writer).target;
        writer.update((s) => ({ ...s, target: "browser" }));
        await stopRemote(previous);
    },

    /** La carte son du serveur reprend la file à partir du titre en cours. */
    async useServer() {
        const ids = remainingTrackIds();
        if (ids.length === 0) return false;
        const outcome = await sendJson("/api/local/play", "POST", { track_ids: ids });
        if (!toastFailure(outcome)) return false;
        if (get(player).playing) player.toggle();
        const previous = get(writer).target;
        writer.update((s) => ({ ...s, target: "local" }));
        serverPanel.set("local");
        if (previous !== "local") await stopRemote(previous);
        return true;
    },

    /** L'appareil `id` devient la sortie et reprend la file à partir du titre en cours. */
    async useRenderer(renderer: NetworkRenderer) {
        const outcome = await putDevice(renderer);
        if (!outcome || !toastFailure(outcome)) return false;
        const result = outcome.result;
        writer.update((s) => ({ ...s, selected: result?.data?.player.device ?? renderer }));
        const ids = remainingTrackIds();
        if (ids.length > 0) {
            // Refus de l'appareil : le son reste où il est
            if (!toastFailure(await sendJson("/api/network/play", "POST", { track_ids: ids }))) return false;
            if (get(player).playing) player.toggle();
        }
        const previous = get(writer).target;
        writer.update((s) => ({ ...s, target: "network" }));
        serverPanel.set("network");
        if (previous !== "network") await stopRemote(previous);
        return true;
    },

    /** L'appareil retenu par le serveur, sans rien y jouer (réglages) ; rend le message d'un refus. */
    async choose(renderer: NetworkRenderer | null, fallback: string): Promise<string | null> {
        const outcome = await putDevice(renderer);
        await this.init(true);
        return outcome && failureOf(outcome, fallback);
    },

    /** L'appareil tel que le panneau de lecture vient de le lire : AirPlay 2 se sait en jouant. */
    deviceRead(device: Pick<NetworkRenderer, "id" | "airplay2">) {
        const { selected } = get(writer);
        if (selected?.id !== device.id || selected.airplay2 === device.airplay2) return;
        writer.update((s) => ({ ...s, selected: s.selected && { ...s.selected, airplay2: device.airplay2 } }));
    },

    /** Oublie les appareils AirPlay 2 associés : leur code sera redemandé. */
    async forgetPaired() {
        toastFailure(await sendJson("/api/network/paired", "DELETE"));
        await this.init(true);
    },

    /** Lecteurs UPnP, AirPlay, télécommande d'ampli : réglage du serveur. */
    async setFamily(key: keyof NetworkFamilies, on: boolean) {
        const families = get(writer).families;
        if (!families) return;
        const next = { ...families, [key]: on };
        writer.update((s) => ({ ...s, families: next }));
        const outcome = await sendJson("/api/network/settings", "PUT", next);
        if (!toastFailure(outcome)) {
            writer.update((s) => ({ ...s, families }));
        } else if (key === "airplay2") {
            // L'autre recherche ne donne pas les mêmes appareils.
            writer.update((s) => ({ ...s, renderers: [], searched: false }));
            await this.init(true);
        }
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
