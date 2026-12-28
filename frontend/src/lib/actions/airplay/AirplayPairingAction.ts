import { get } from "svelte/store";

import AirplayPairingPopin from "#lib/components/player/AirplayPairingPopin.svelte";
import { t } from "#lib/i18n/i18n.ts";
import { popinStore } from "#lib/stores/ui/popin/popin.store.ts";

/** `paired` : l'appareil est associé, et déjà la sortie du serveur. `airplay1` : s'en passer. */
export type PairingOutcome = "paired" | "airplay1" | null;

/** Demande le code affiché par l'appareil ; `null` si la fenêtre est fermée avant la fin. */
export function askAirplayCode(device: { id: string; name: string }): Promise<PairingOutcome> {
    return new Promise((resolve) => {
        popinStore.open(get(t)("server.airplay2_code_title"), AirplayPairingPopin, { device, onoutcome: resolve }, { flush: true, icon: "material-symbols:airplay-rounded" });
    });
}
