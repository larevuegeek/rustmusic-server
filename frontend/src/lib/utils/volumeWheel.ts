import { get } from "svelte/store";

import { player } from "#lib/stores/player/player.store.ts";
import { WheelNotches } from "#lib/utils/wheelNotches.ts";

/**
 * Action `use:volumeWheel` : la molette règle le volume par pas de 5 (1 avec Maj), sans
 * faire défiler la page derrière. `onchange` : après chaque réglage (niveau affiché un instant).
 */
export function volumeWheel(node: HTMLElement, onchange?: () => void) {
    const notches = new WheelNotches();
    const onWheel = (e: WheelEvent) => {
        e.preventDefault();
        e.stopPropagation();
        const change = notches.volume(e);
        if (!change) return;
        player.setVolume((Math.round(get(player).volume * 100) + change) / 100);
        onchange?.();
    };
    // `passive: false` : sans quoi le navigateur ferait défiler quand même.
    node.addEventListener("wheel", onWheel, { passive: false });
    return { destroy: () => node.removeEventListener("wheel", onWheel) };
}
