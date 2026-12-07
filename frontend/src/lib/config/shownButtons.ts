// Boutons facultatifs de l'interface (#61) : chacun se masque depuis Apparence › Boutons
// affichés. Le réglage `hidden_buttons` liste, en JSON, ceux que le profil a masqués.

export type ButtonKey =
  | "home_customize" | "home_add_music"
  | "topbar_sidebar" | "topbar_history" | "topbar_mini"
  | "collapsed_library" | "collapsed_folders"
  | "player_like" | "player_queue" | "player_lyrics" | "player_add_playlist";

export type ButtonZone = { titre: string; icone: string; boutons: { cle: ButtonKey; label: string }[] };

/** Par zone de l'écran, dans l'ordre où on les y voit. */
export const BUTTON_ZONES: ButtonZone[] = [
  { titre: "nav.home", icone: "material-symbols:home-outline-rounded", boutons: [
    { cle: "home_customize", label: "home.customize" },
    { cle: "home_add_music", label: "home.add_music" },
  ] },
  { titre: "settings.buttons_topbar", icone: "material-symbols:top-panel-open-outline-rounded", boutons: [
    { cle: "topbar_sidebar", label: "sidebar.collapse" },
    { cle: "topbar_history", label: "settings.button_history" },
    { cle: "topbar_mini", label: "mini.enter" },
  ] },
  { titre: "settings.buttons_collapsed", icone: "material-symbols:left-panel-close-outline-rounded", boutons: [
    { cle: "collapsed_library", label: "sidebar.change_library" },
    { cle: "collapsed_folders", label: "sidebar.library_folders" },
  ] },
  { titre: "settings.buttons_player", icone: "material-symbols:play-circle-outline-rounded", boutons: [
    { cle: "player_like", label: "player.like" },
    { cle: "player_queue", label: "player.queue" },
    { cle: "player_lyrics", label: "player.lyrics" },
    { cle: "player_add_playlist", label: "menu.add_to_playlist" },
  ] },
];

const CLES = new Set<string>(BUTTON_ZONES.flatMap((z) => z.boutons.map((b) => b.cle)));

/** Les boutons masqués (clés connues seulement ; un réglage illisible n'en masque aucun). */
export function hiddenButtons(saved: string | null | undefined): Set<ButtonKey> {
  try {
    const v = JSON.parse(saved ?? "[]");
    return new Set(Array.isArray(v) ? v.filter((c): c is ButtonKey => typeof c === "string" && CLES.has(c)) : []);
  } catch {
    return new Set();
  }
}

/** La liste enregistrée après avoir masqué ou réaffiché `cle`. */
export function toggleButton(saved: string | null | undefined, cle: ButtonKey): string {
  const masques = hiddenButtons(saved);
  if (masques.has(cle)) masques.delete(cle);
  else masques.add(cle);
  return JSON.stringify([...masques]);
}
