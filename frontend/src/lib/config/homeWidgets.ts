// Les blocs de l'accueil, dans leur ordre par défaut, avec la clé de leur titre.
// Même liste et même règle d'ordre que RustMusic 0.5.1.

export const HOME_WIDGETS = [
  { cle: "resume", titre: "podcasts.resume_listening" },
  { cle: "for_you", titre: "home.for_you" },
  { cle: "custom_mixes", titre: "mix_view.yours" },
  { cle: "decades", titre: "home.decades" },
  { cle: "playlists", titre: "playlists_view.home_title" },
  { cle: "genres", titre: "home.explore_genres" },
  { cle: "recently_added", titre: "home.recently_added" },
  { cle: "recently_played", titre: "home.recently_played" },
] as const;

export type HomeWidget = (typeof HOME_WIDGETS)[number]["cle"];

const CLES: readonly HomeWidget[] = HOME_WIDGETS.map((w) => w.cle);

function liste(saved: string | null | undefined): string[] {
  try {
    const v = JSON.parse(saved ?? "[]");
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string") : [];
  } catch {
    return [];
  }
}

/** L'ordre enregistré, sans clé inconnue ni doublon ; chaque bloc absent (nouveau bloc)
 *  suit celui qui le précède par défaut, ou ouvre la liste s'il n'en a aucun. */
export function widgetOrder(saved: string | null | undefined): HomeWidget[] {
  const ordre: HomeWidget[] = [];
  for (const c of liste(saved)) {
    if ((CLES as readonly string[]).includes(c) && !ordre.includes(c as HomeWidget)) ordre.push(c as HomeWidget);
  }
  CLES.forEach((cle, i) => {
    if (ordre.includes(cle)) return;
    const avant = CLES.slice(0, i).reverse().find((p) => ordre.includes(p));
    ordre.splice(avant ? ordre.indexOf(avant) + 1 : 0, 0, cle);
  });
  return ordre;
}

/** Les blocs masqués (clés connues seulement). */
export function hiddenWidgets(saved: string | null | undefined): HomeWidget[] {
  return liste(saved).filter((c): c is HomeWidget => (CLES as readonly string[]).includes(c));
}
