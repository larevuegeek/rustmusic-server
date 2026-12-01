import { get } from "svelte/store";

import WhatsNewPopin from "$lib/components/whatsnew/WhatsNewPopin.svelte";
import { miniPlayerActive } from "$lib/stores/ui/miniPlayer.store";
import { popinStore } from "$lib/stores/ui/popin/popin.store";
import { whatsNew } from "$lib/stores/ui/whatsNew.store";

/** Ouvre les nouveautés ; `open` retombe à la fermeture (la carte de soutien attend). */
export function openWhatsNew() {
    if (!whatsNew.hasSlides) return;
    whatsNew.markViewed();
    whatsNew.setOpen(true);
    popinStore.open(`RustMusic ${whatsNew.version}`, WhatsNewPopin, {}, { size: "lg", flush: true, icon: "material-symbols:campaign-outline-rounded" });
    const unsubscribe = popinStore.subscribe((s) => {
        if (s.component === WhatsNewPopin) return;
        whatsNew.setOpen(false);
        queueMicrotask(() => unsubscribe());
    });
}

/**
 * À l'arrivée dans l'application : s'il y a du neuf et qu'on ne l'a pas masqué.
 * Sans bibliothèque (première installation), l'accueil guide déjà : rien de « nouveau ».
 * Rend la fonction qui annule l'ouverture différée.
 */
export function showWhatsNewIfDue(hasLibraries: boolean): () => void {
    if (!whatsNew.hasSlides || get(whatsNew).hidden || !hasLibraries) return () => {};
    const timer = setTimeout(() => {
        if (!get(popinStore).isOpen && !get(miniPlayerActive)) openWhatsNew();
    }, 1200);
    return () => clearTimeout(timer);
}
