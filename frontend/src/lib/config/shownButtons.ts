// Boutons facultatifs de l'interface (#61) : chacun se masque depuis Apparence › Boutons
// affichés. Le réglage `hidden_buttons` liste, en JSON, ceux que le profil a masqués ;
// quelques-uns gardent leur propre réglage, plus ancien (`setting`), pour ne pas perdre
// les choix déjà faits.
import type { ProfilSettings, SettingKey } from "$lib/stores/settings/settings.store";

export type ButtonKey =
  | "home_customize" | "home_add_music" | "home_subtitles"
  | "topbar_sidebar" | "topbar_history" | "topbar_search" | "topbar_sleep" | "topbar_mini" | "topbar_whats_new" | "topbar_theme" | "topbar_profile"
  | "expanded_open" | "expanded_footer" | "expanded_settings" | "expanded_folders" | "expanded_rescan"
  | "collapsed_library" | "collapsed_folders" | "collapsed_rescan" | "collapsed_profile"
  | "player_like" | "player_queue" | "player_lyrics" | "player_add_playlist";

export type ButtonEntry = {
  cle: ButtonKey;
  label: string;
  /** Réglage `'true'` / `'false'` qui décide à la place de `hidden_buttons`. */
  setting?: SettingKey;
  /** Toujours affiché : pourquoi (clé de texte), en info-bulle. */
  locked?: string;
  /** Sans effet quand ce bouton-là est masqué (le pied de barre emporte les siens). */
  within?: ButtonKey;
};

/** `etat` : la zone ne se voit que dans cet état de la barre latérale. */
export type ButtonZone = { titre: string; icone: string; etat?: "expanded" | "collapsed"; boutons: ButtonEntry[] };

/** Par zone de l'écran, dans l'ordre où on les y voit. */
export const BUTTON_ZONES: ButtonZone[] = [
  { titre: "nav.home", icone: "material-symbols:home-outline-rounded", boutons: [
    { cle: "home_customize", label: "home.customize" },
    { cle: "home_add_music", label: "home.add_music" },
    // Pas un bouton : la phrase sous le titre des sections (Pour vous, Décennies, Playlists…).
    { cle: "home_subtitles", label: "settings.button_home_subtitles" },
  ] },
  { titre: "settings.buttons_topbar", icone: "material-symbols:top-panel-open-outline-rounded", boutons: [
    { cle: "topbar_sidebar", label: "settings.button_sidebar_toggle" },
    { cle: "topbar_history", label: "settings.button_history" },
    { cle: "topbar_search", label: "settings.button_search" },
    { cle: "topbar_sleep", label: "settings.button_sleep", setting: "show_sleep_timer" },
    { cle: "topbar_mini", label: "mini.enter" },
    { cle: "topbar_whats_new", label: "settings.button_whats_new", setting: "show_whats_new_button" },
    { cle: "topbar_theme", label: "settings.button_theme", setting: "show_theme_toggle" },
    // Seul accès aux réglages toujours à l'écran (la barre latérale se replie, son pied se masque).
    { cle: "topbar_profile", label: "settings.button_profile", locked: "settings.button_profile_locked" },
  ] },
  { titre: "settings.buttons_expanded", icone: "material-symbols:left-panel-open-outline-rounded", etat: "expanded", boutons: [
    { cle: "expanded_open", label: "settings.button_open", setting: "show_open_buttons" },
    { cle: "expanded_footer", label: "settings.button_footer" },
    { cle: "expanded_settings", label: "sidebar.settings", within: "expanded_footer" },
    { cle: "expanded_folders", label: "sidebar.library_folders", within: "expanded_footer" },
    { cle: "expanded_rescan", label: "sidebar.rescan_title", within: "expanded_footer" },
  ] },
  { titre: "settings.buttons_collapsed", icone: "material-symbols:left-panel-close-outline-rounded", etat: "collapsed", boutons: [
    { cle: "collapsed_library", label: "sidebar.change_library" },
    { cle: "collapsed_folders", label: "sidebar.library_folders" },
    { cle: "collapsed_rescan", label: "sidebar.rescan_title" },
    { cle: "collapsed_profile", label: "settings.button_profile" },
  ] },
  { titre: "settings.buttons_player", icone: "material-symbols:play-circle-outline-rounded", boutons: [
    { cle: "player_like", label: "player.like" },
    { cle: "player_queue", label: "player.queue" },
    { cle: "player_lyrics", label: "player.lyrics" },
    { cle: "player_add_playlist", label: "menu.add_to_playlist" },
  ] },
];

const ENTREES = new Map<ButtonKey, ButtonEntry>(BUTTON_ZONES.flatMap((z) => z.boutons.map((b) => [b.cle, b] as const)));

/** Les boutons masqués (clés connues seulement ; un réglage illisible n'en masque aucun). */
export function hiddenButtons(saved: string | null | undefined): Set<ButtonKey> {
  try {
    const v = JSON.parse(saved ?? "[]");
    return new Set(Array.isArray(v) ? v.filter((c): c is ButtonKey => typeof c === "string" && ENTREES.has(c as ButtonKey)) : []);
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

type Reglages = Pick<ProfilSettings, "hidden_buttons"> & Partial<ProfilSettings>;

/** Le choix fait pour ce bouton, sans regarder le bouton qui le contient. */
export function isButtonChecked(s: Reglages, cle: ButtonKey): boolean {
  const e = ENTREES.get(cle);
  if (!e || e.locked) return true;
  if (e.setting) return s[e.setting] !== "false";
  return !hiddenButtons(s.hidden_buttons).has(cle);
}

/** Le bouton est-il à l'écran (en tenant compte du bouton qui le contient) ? */
export function isButtonShown(s: Reglages, cle: ButtonKey): boolean {
  const e = ENTREES.get(cle);
  return isButtonChecked(s, cle) && (!e?.within || isButtonShown(s, e.within));
}

/** Le réglage à écrire pour masquer ou réafficher `cle` ; rien pour un bouton imposé. */
export function toggleShown(s: Reglages, cle: ButtonKey): [SettingKey, string] | null {
  const e = ENTREES.get(cle);
  if (!e || e.locked) return null;
  if (e.setting) return [e.setting, s[e.setting] === "false" ? "true" : "false"];
  return ["hidden_buttons", toggleButton(s.hidden_buttons, cle)];
}
