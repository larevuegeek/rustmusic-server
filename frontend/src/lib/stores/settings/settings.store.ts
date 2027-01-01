import { get, writable } from "svelte/store";

import { sendJson } from "#lib/api/json.ts";
import { toastFailure } from "#lib/api/notify.ts";
import { applyEco, isEco } from "#lib/utils/ecoMode.ts";

// Réglages du profil (clé → valeur texte, comme la table `settings` de la
// 0.4), gardés par le serveur : GET/PUT /api/account/settings. Un réglage
// absent garde sa valeur par défaut, celle de la 0.4 ; le remettre à `null`
// côté serveur le ramène à ce défaut.
//
// Seules les clés qui ont un sens dans un navigateur sont reprises : pas de
// lancement au démarrage, de zone de notification ni de WASAPI ici.
const DEFAULTS = {
    // ─── Général ───
    /** 'true' | 'false' — un simple clic lance le morceau. */
    single_click_play: "false",
    /** 'true' | 'false' — le dernier morceau repart à la seconde où on l'a laissé. */
    resume_playback: "true",
    /** 'true' | 'false' — le dernier morceau repart à l'ouverture de la page. */
    play_on_start: "false",
    /** 'auto' (1 min ou la moitié) | '25' | '50' | '75' | '80' | '90' — % écouté pour compter une écoute. */
    listen_threshold: "auto",
    /** 'true' | 'false' — enchaînement sans blanc (préchargement du suivant). */
    gapless: "true",
    /** 'true' | 'false' — au bout de la file, des titres proches de la bibliothèque la prolongent. */
    endless_play: "false",
    /** 'true' | 'false' — l'écran ne se met pas en veille pendant la lecture (Wake Lock). */
    prevent_sleep: "true",
    /** 'true' | 'false' — commandes multimédia du système (Media Session). */
    system_media_controls: "true",
    /** 'true' | 'false' — notification au changement de morceau. */
    show_notifications: "false",
    show_sleep_timer: "true",
    show_whats_new_button: "true",
    show_theme_toggle: "true",

    // ─── Paroles ───
    /** 'true' | 'false' — paroles de LRCLIB enregistrées d'office à côté du morceau. */
    lyrics_autosave: "false",
    /** 'lrc' | 'lyricsfile' | 'both' — fichiers écrits par « Enregistrer les paroles ». */
    lyrics_save_format: "lrc",
    /** 'true' | 'false' — mot à mot quand le Lyricsfile le permet, sinon ligne à ligne. */
    lyrics_word_sync: "true",
    /** 'true' | 'false' — seulement des paroles synchronisées : un texte sans horodatage ne s'affiche pas. */
    lyrics_synced_only: "false",

    // ─── Apparence ───
    /** '#rrggbb' ; vide = vert d'origine. */
    accent_color: "",
    /** 'true' | 'false' — termes techniques soulignés, expliqués au clic. */
    show_help_bubbles: "true",
    /** 'precomputed' | 'live' — fonds flous calculés par le serveur, ou par le navigateur. */
    blurred_backgrounds: "precomputed",
    /** 'true' | 'false' — mode économe : ni flou, ni animation, ni décor (voir `ecoMode`). */
    eco_mode: "false",
    /** Avant le mode économe : 'light' le vaut encore, il n'est plus proposé. */
    visual_effects: "auto",
    /** 'true' | 'false' — le cœur des favoris, partout. */
    show_favorites: "true",
    show_recent_in_home: "true",
    show_liked_in_home: "true",
    /** Blocs de l'accueil, en JSON : ordre choisi et blocs masqués (voir `homeWidgets`). */
    home_order: "[]",
    home_hidden: "[]",
    /** Tailles (S, M, L, XL) et hauteurs choisies des blocs, en JSON (voir `homeLayout`). */
    home_sizes: "{}",
    home_heights: "{}",
    /** Boutons facultatifs masqués, en JSON (voir `shownButtons`). */
    hidden_buttons: "[]",
    /** 'center' | 'left' — barre de recherche du haut centrée ou à gauche (#88). */
    top_search_align: "center",
    /** 'sidebar' | 'top' | 'both' — où proposer les sections d'une bibliothèque. */
    library_tabs_position: "sidebar",
    /** Sections retenues, en JSON. */
    library_tabs: '["tracks","artists","albums","genres","folders"]',
    /** 'vertical' | 'horizontal' — bulle du volume du mini-lecteur. */
    mini_volume_layout: "vertical",
    /** 'true' | 'false' — portraits d'artistes cherchés sur Deezer à l'ouverture d'une fiche. */
    auto_download_artist_images: "true",

    // ─── Barre latérale (habillage, lue par shellSettings) ───
    sidebar_collapsed: "false",
    sidebar_footer_collapsed: "false",
    pins_hint_dismissed: "false",
    show_open_buttons: "true",
    /** 'true' | 'false' — section Playlists de la barre latérale. */
    show_sidebar_playlists: "true",
    show_liked_in_playlists: "true",
    show_recent_in_playlists: "true",
    show_pinned_albums: "true",
    show_pinned_artists: "true",
    /** Ordre des sections de la barre latérale, en JSON (`playlists`, `online`, `pins`). */
    sidebar_order: '["playlists","online","pins"]',
    /** Ordre de la section Playlists, en JSON : `playlist:<id>`, `liked`, `recent`. */
    sidebar_playlists_order: "[]",

    // ─── Lecteur ───
    /** 'original' | 'auto' | 'aac_256' | 'aac_160' | 'aac_96' — qualité du flux du
     *  lecteur web ; « auto » passe en AAC 160 sur réseau mobile ou en économie de données. */
    stream_quality: "original",
    /** 'true' | 'false' — un album présent en plusieurs qualités n'a qu'une fiche, un titre qu'une ligne. */
    merge_versions: "true",
    /** 'best' | 'cd' | 'light' — la qualité lue quand un album en a plusieurs. */
    preferred_quality: "best",
    /** 'true' | 'false' — lecteur réduit à une vignette en bas à gauche. */
    player_collapsed: "false",

    // ─── Télécommande d'ampli (activée sur le serveur, par un administrateur) ───
    /** 'true' | 'false' — panneau de la télécommande sorti. */
    amp_remote_open: "false",
    /** 'true' | 'false' — télécommande réduite à l'afficheur et au volume. */
    amp_remote_mini: "false",

    // ─── En ligne ───
    /** 'true' | 'false' — podcasts, désactivés par défaut. */
    podcasts: "false",
    // Lecture (flux ou téléchargé), vitesse, vérification et ménage des épisodes sont
    // des réglages du serveur (GET/PUT /api/admin/settings/online), pas du profil.
    /** Pays de l'annuaire (« FR »…) ; vide = celui du navigateur. */
    podcast_country: "",
    /** 'true' | 'false' — radios, désactivées par défaut. */
    radios: "false",
    /** Pays des radios populaires ; vide = celui du navigateur. */
    radio_country: "",

    // ─── Thème (appliqué par theme.store, gardé aussi par navigateur pour l'afficher sans attendre) ───
    /** 'auto' | 'light' | 'dark' ; vide = le choix de ce navigateur. */
    theme: "",
    /** 'normal' | 'high' ; vide = le choix de ce navigateur. */
    contrast: "",

    // ─── Panneaux File et Paroles ───
    /** 'true' | 'false' — le panneau « En cours » occupe la gauche (sinon le fond flouté seul). */
    now_playing_stage: "true",
    /** 'interface' | 'cover' — derrière le lecteur et la file : la page en transparence, ou la pochette floutée (#93, #94). */
    now_playing_backdrop: "interface",
    /** 'shutters' | 'fade' — le lecteur et la file glissent l'un vers l'autre, ou apparaissent en fondu (#94). */
    now_playing_motion: "shutters",

    // ─── Recherche ───
    /** Recherches récentes : éléments ouverts depuis la recherche, en JSON (voir `searchHistory`). */
    search_history: "[]",
    /** '0' | '5' | '10' | '20' — nombre gardé ; '0' = pas d'historique. */
    search_history_size: "5",
    /** 'list' | 'tiles' — présentation dans la liste de la recherche. */
    search_history_view: "list",

    // ─── Raccourcis ───
    /** JSON des raccourcis modifiés ; vide = touches par défaut. */
    shortcuts: "",
};

export type SettingKey = keyof typeof DEFAULTS;
export type ProfilSettings = Record<SettingKey, string>;

export const settingsDefaults: ProfilSettings = { ...DEFAULTS };

const writer = writable<ProfilSettings>({ ...DEFAULTS });

/** Vrai une fois les réglages du profil reçus (avant : les défauts). */
export const settingsLoaded = writable(false);

// Favoris coupés : le cœur (classe `favori`) disparaît de partout d'un coup,
// plutôt qu'une condition dans chaque composant (layout.css).
writer.subscribe((s) => {
    if (typeof document !== "undefined") document.documentElement.dataset.favoris = s.show_favorites === "false" ? "off" : "on";
});

// Mode économe : seulement une fois les réglages connus, sinon les défauts effaceraient ce que
// le navigateur a retenu.
let known = false;
writer.subscribe((s) => {
    if (known && typeof document !== "undefined") applyEco(isEco(s));
});

const isKey = (key: string): key is SettingKey => key in DEFAULTS;

function merge(data: Record<string, string> | null | undefined) {
    const kept = Object.entries(data ?? {}).filter(([key]) => isKey(key));
    known = true;
    writer.set({ ...DEFAULTS, ...Object.fromEntries(kept) });
}

/** GET /api/account/settings ; sans réponse du serveur, les défauts restent. */
async function load(fetchFn: typeof fetch = fetch) {
    const { result } = await sendJson<Record<string, string>>("/api/account/settings", "GET", undefined, fetchFn);
    if (result?.valid && result.data) merge(result.data);
    settingsLoaded.set(true);
}

/**
 * Pose plusieurs réglages d'un coup. L'interface suit tout de suite ; la
 * valeur par défaut part en `null` (le serveur retire la ligne), pour que
 * « Rétablir » laisse la table propre. Refusé, l'interface revient en arrière.
 */
async function setMany(values: Partial<ProfilSettings>): Promise<boolean> {
    const before = get(writer);
    known = true;
    writer.update((s) => ({ ...s, ...values }));
    const settings = Object.fromEntries(Object.entries(values).map(([key, value]) => [key, value === DEFAULTS[key as SettingKey] ? null : value]));
    const outcome = await sendJson<Record<string, string>>("/api/account/settings", "PUT", { settings });
    if (!toastFailure(outcome)) {
        // Seulement ce qui n'a pas rechangé depuis.
        const refused = (Object.keys(values) as SettingKey[]).filter((key) => get(writer)[key] === values[key]);
        writer.update((s) => ({ ...s, ...Object.fromEntries(refused.map((key) => [key, before[key]])) }));
        return false;
    }
    // « Un clic = lecture » est aussi lu par les lignes de morceaux (trackPrefs, chargé à part) : il suit.
    if ("single_click_play" in values) {
        const { trackPrefs } = await import("#lib/stores/library/trackColumns.store.ts");
        if (get(trackPrefs).single_click_play !== values.single_click_play) await trackPrefs.set("single_click_play", values.single_click_play ?? DEFAULTS.single_click_play);
    }
    return true;
}

export const settingsStore = {
    subscribe: writer.subscribe,
    load,
    setMany,
    set: (key: SettingKey, value: string) => setMany({ [key]: value }),
    get: (key: SettingKey): string => get(writer)[key],
    /** Inverse un réglage oui / non. */
    toggle: (key: SettingKey) => setMany({ [key]: get(writer)[key] === "true" ? "false" : "true" }),
    /** Ramène des réglages à leur valeur par défaut. */
    reset: (keys: SettingKey[]) => setMany(Object.fromEntries(keys.map((k) => [k, DEFAULTS[k]]))),
    /** Après un changement de profil : les réglages du nouveau. */
    reload: () => load(),
};
