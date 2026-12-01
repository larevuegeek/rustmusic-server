// Effets des réglages Général (0.4) sur la lecture de l'onglet :
// - « Empêcher la mise en veille » : l'écran reste allumé pendant la lecture (Wake Lock) ;
// - « Notifications » : le morceau suivant s'annonce quand l'onglet est en arrière-plan ;
// - « Lancer la lecture à l'ouverture » : la file reprise repart d'elle-même.

import { get } from "svelte/store";

import { player } from "$lib/stores/player/player.store";
import { settingsLoaded, settingsStore } from "$lib/stores/settings/settings.store";
import { coverUrl } from "$lib/utils/cover";

type WakeLockSentinelLike = { release(): Promise<void>; released: boolean };

let verrou: WakeLockSentinelLike | null = null;

async function garderEveille(on: boolean) {
    const wakeLock = (navigator as Navigator & { wakeLock?: { request(type: "screen"): Promise<WakeLockSentinelLike> } }).wakeLock;
    if (!wakeLock) return;
    if (on && (!verrou || verrou.released) && document.visibilityState === "visible") {
        verrou = await wakeLock.request("screen").catch(() => null);
    } else if (!on && verrou) {
        await verrou.release().catch(() => {});
        verrou = null;
    }
}

/** Démarre les effets ; rend la fonction qui les arrête. */
export function startPlaybackEffects(): () => void {
    let dernierMorceau: string | null = null;

    const unsubscribe = player.subscribe((s) => {
        const reglages = get(settingsStore);
        void garderEveille(s.playing && reglages.prevent_sleep !== "false");

        // Annonce du morceau qui commence, seulement si l'onglet n'est pas regardé
        const track = s.media ? null : (s.queue[s.index] ?? null);
        const cle = track?.id ?? null;
        if (cle === dernierMorceau) return;
        dernierMorceau = cle;
        if (!track || !s.playing || reglages.show_notifications !== "true") return;
        if (typeof Notification === "undefined" || Notification.permission !== "granted" || document.visibilityState === "visible") return;
        const icon = coverUrl(track.thumbnail_path) ?? undefined;
        new Notification(track.title ?? "", { body: [track.artist, track.album].filter(Boolean).join(" · "), icon, silent: true, tag: "rustmusic-track" });
    });

    // Le verrou tombe quand l'onglet passe en arrière-plan : il se reprend au retour.
    const onVisible = () => void garderEveille(get(player).playing && settingsStore.get("prevent_sleep") !== "false");
    document.addEventListener("visibilitychange", onVisible);

    return () => {
        unsubscribe();
        document.removeEventListener("visibilitychange", onVisible);
        void garderEveille(false);
    };
}

/** Après la reprise de la file : relance le morceau si le réglage le demande (le navigateur peut refuser sans geste). */
export function playOnStartIfWanted() {
    if (!get(settingsLoaded) || settingsStore.get("play_on_start") !== "true") return;
    const s = get(player);
    if (!s.playing && !s.media && s.queue[s.index]) player.toggle();
}
