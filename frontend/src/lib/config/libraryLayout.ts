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

/** Années, Qualité, Mix, Playlists décochés d'office : une 7e tuile ajouterait une ligne. */
export const ONGLETS_PAR_DEFAUT: LibraryTabKey[] = ORDRE_ONGLETS.filter((c) => !["years", "quality", "mixes", "playlists"].includes(c));

export function readPlacement(brut: string | undefined): PlacementOnglets {
  return brut === "sidebar" || brut === "top" || brut === "both" ? brut : PLACEMENT_PAR_DEFAUT;
}

/**
 * Lit les sections retenues, dans l'ordre choisi (les tuiles se réorganisent) ; un
 * réglage abîmé (clés inconnues, doublons, vide) retombe sur le défaut.
 */
export function readTabs(brut: string | undefined): LibraryTabKey[] {
  if (!brut) return [...ONGLETS_PAR_DEFAUT];
  try {
    const v = JSON.parse(brut);
    if (!Array.isArray(v)) return [...ONGLETS_PAR_DEFAUT];
    const sortie = [...new Set(v.filter((c): c is LibraryTabKey => ORDRE_ONGLETS.includes(c)))];
    return sortie.length > 0 ? sortie : [...ONGLETS_PAR_DEFAUT];
  } catch {
    return [...ONGLETS_PAR_DEFAUT];
  }
}

/**
 * Les sections à afficher, dans l'ordre retenu. Une section décochée n'apparaît
 * jamais, même visitée en passant (un clic sur l'année du lecteur) : #61.
 * Les écrans de travail du serveur (statistiques, gestion, atelier) n'y entrent pas.
 */
export function resolveTabs(cles: LibraryTabKey[]): LibraryTab[] {
  return cles.flatMap((cle) => ONGLETS_CHOISISSABLES.filter((o) => o.key === cle));
}

/**
 * Coche ou décoche une section. Décochée, elle s'en va ; recochée, elle revient à sa
 * place de référence, après la dernière section retenue qui la précède (la voir sauter
 * en dernier désorienterait). `null` si plus rien ne resterait.
 */
export function toggleTab(cles: LibraryTabKey[], cle: LibraryTabKey): LibraryTabKey[] | null {
  if (cles.includes(cle)) {
    const reste = cles.filter((c) => c !== cle);
    return reste.length > 0 ? reste : null;
  }
  const avant = ORDRE_ONGLETS.slice(0, ORDRE_ONGLETS.indexOf(cle)).filter((c) => cles.includes(c));
  const at = avant.length > 0 ? cles.indexOf(avant[avant.length - 1]) + 1 : 0;
  return [...cles.slice(0, at), cle, ...cles.slice(at)];
}

/** Déplace la section `de` à la place `vers` (indices dans `cles`). */
export function moveTab(cles: LibraryTabKey[], de: number, vers: number): LibraryTabKey[] {
  if (de === vers || de < 0 || vers < 0 || de >= cles.length || vers >= cles.length) return cles;
  const suivant = [...cles];
  const [cle] = suivant.splice(de, 1);
  suivant.splice(vers, 0, cle);
  return suivant;
}
