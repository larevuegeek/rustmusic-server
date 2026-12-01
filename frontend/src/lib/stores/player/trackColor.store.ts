// Couleur du morceau en cours, lue sur sa pochette : `h` teinte OKLCH, `s`
// intensité (0 gris → 1 franc). Partagée par le dock, le mini et le
// micro-lecteur ; ne se recalcule qu'au changement de pochette (comme la 0.4).

import { derived } from "svelte/store";

import { player } from "$lib/stores/player/player.store";
import { coverColor, type CouleurPochette } from "$lib/utils/coverColor";
import { coverUrl } from "$lib/utils/cover";

/** L'image du morceau ou du média en cours, `null` sans rien à lire. */
export const coverOfPlayer = derived(player, ($p) => {
    if ($p.media) return $p.media.image;
    const track = $p.queue[$p.index];
    return coverUrl(track?.thumbnail_path);
});

let derniere = "";
let teinte = 150;

// Sans pochette lisible, la teinte reste et l'intensité tombe : le lecteur passe au gris.
export const couleurMorceau = derived(
    coverOfPlayer,
    ($src, set) => {
        const cle = $src ?? "";
        if (cle === derniere) return;
        derniere = cle;
        if (!cle) {
            set({ h: teinte, s: 0 });
            return;
        }
        coverColor(cle).then((c) => {
            if (derniere !== cle) return;
            if (c) teinte = c.h;
            set({ h: teinte, s: c?.s ?? 0 });
        });
    },
    { h: 150, s: 0 } as CouleurPochette,
);
