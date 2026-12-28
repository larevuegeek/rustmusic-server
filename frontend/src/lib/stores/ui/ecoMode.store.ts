import { derived } from "svelte/store";

import { settingsStore } from "#lib/stores/settings/settings.store.ts";
import { ecoSettings, isEco } from "#lib/utils/ecoMode.ts";

/** Mode économe du profil : pour ne pas dessiner un fond flou ; les animations suivent la classe `eco`. */
export const ecoMode = derived(settingsStore, isEco);

export const setEcoMode = (on: boolean) => settingsStore.setMany(ecoSettings(on));
