// Réglages de navigation d'une bibliothèque (0.4) : où proposer ses sections
// (`library_tabs_position`) et lesquelles (`library_tabs`). Lus par la page Apparence,
// les tuiles de la barre latérale, la rangée d'onglets du haut et les menus « … » de la
// barre ; les sections elles-mêmes sont décrites par libraryTabs.ts.
import { ONGLETS_BIBLIOTHEQUE, type LibraryTab, type LibraryTabKey } from "$lib/config/libraryTabs";

export type PlacementOnglets = "sidebar" | "top" | "both";

export const PLACEMENT_PAR_DEFAUT: PlacementOnglets = "sidebar";

/** Les sections qu'on peut retenir : celles de la 0.4, pas les écrans de travail du serveur. */
export const ONGLETS_CHOISISSABLES = ONGLETS_BIBLIOTHEQUE.filter((o) => !["stats", "manage", "tags"].includes(o.key));
export const ORDRE_ONGLETS: LibraryTabKey[] = ONGLETS_CHOISISSABLES.map((o) => o.key);

/** Années, Mix, Playlists décochés d'office : une 7e tuile ajouterait une ligne. */
export const ONGLETS_PAR_DEFAUT: LibraryTabKey[] = ORDRE_ONGLETS.filter((c) => c !== "years" && c !== "mixes" && c !== "playlists");

export function readPlacement(brut: string | undefined): PlacementOnglets {
  return brut === "sidebar" || brut === "top" || brut === "both" ? brut : PLACEMENT_PAR_DEFAUT;
}

/** Lit les sections retenues ; un réglage abîmé (clés inconnues, doublons, vide) retombe sur le défaut. */
export function readTabs(brut: string | undefined): LibraryTabKey[] {
  if (!brut) return [...ONGLETS_PAR_DEFAUT];
  try {
    const v = JSON.parse(brut);
    if (!Array.isArray(v)) return [...ONGLETS_PAR_DEFAUT];
    const sortie = [...new Set(v.filter((c): c is LibraryTabKey => ORDRE_ONGLETS.includes(c)))];
    sortie.sort((a, b) => ORDRE_ONGLETS.indexOf(a) - ORDRE_ONGLETS.indexOf(b));
    return sortie.length > 0 ? sortie : [...ONGLETS_PAR_DEFAUT];
  } catch {
    return [...ONGLETS_PAR_DEFAUT];
  }
}

/**
 * Les sections à afficher, dans l'ordre de référence. `courant` est ajouté même masqué
 * (0.4) : on arrive sur un genre depuis un album, et une barre qui n'indique pas où l'on
 * est ment. Les écrans de travail du serveur (statistiques, gestion, atelier) n'y entrent pas.
 */
export function resolveTabs(cles: LibraryTabKey[], courant?: LibraryTabKey | null): LibraryTab[] {
  const sortie = ONGLETS_CHOISISSABLES.filter((o) => cles.includes(o.key));
  if (courant && ORDRE_ONGLETS.includes(courant) && !cles.includes(courant)) {
    // À sa place d'origine : le voir sauter en le cochant désorienterait.
    const rang = ORDRE_ONGLETS.indexOf(courant);
    const avant = sortie.filter((o) => ORDRE_ONGLETS.indexOf(o.key) < rang).length;
    sortie.splice(avant, 0, ONGLETS_CHOISISSABLES[rang]);
  }
  return sortie;
}
