import type { SettingKey } from "#lib/stores/settings/settings.store.ts";

// Sections des réglages, dans l'ordre de la navigation de la 0.4 : d'abord celles
// du profil (général, apparence…), puis celles du compte, celles du serveur
// (administrateurs) et l'aide. Chaque section est une sous-route de /account/settings.
export type SettingsSection = {
  id: string;
  icon: string;
  labelKey: string;
  /** Sous-titre court, dans la navigation. */
  hintKey: string;
  /** Phrase d'en-tête de la page. */
  descKey: string;
  /** Réglages du profil comptés par « N modifié(s) » et remis par « Rétablir ». */
  cles?: SettingKey[];
  /** Intitulé de groupe au-dessus, dans la navigation. */
  groupeKey?: string;
  /** Réservée aux administrateurs (les appareils et la machine du serveur). */
  admin?: boolean;
};

export const settingsSections: SettingsSection[] = [
  {
    id: "general", icon: "material-symbols:tune-rounded",
    labelKey: "settings.general", hintKey: "server.settings_general_hint", descKey: "server.settings_general_desc",
    cles: [
      "play_on_start", "single_click_play", "resume_playback", "listen_threshold", "stream_quality", "merge_versions", "preferred_quality", "gapless", "endless_play", "prevent_sleep",
      "system_media_controls", "show_notifications",
      "lyrics_autosave", "lyrics_save_format", "lyrics_word_sync", "lyrics_synced_only",
    ],
  },
  {
    id: "appearance", icon: "material-symbols:palette-outline-rounded",
    labelKey: "settings.appearance", hintKey: "settings.appearance_hint", descKey: "settings.appearance_desc",
    cles: [
      // Thème et contraste : aussi retenus par le navigateur, « Rétablir » ne les touche pas.
      "accent_color", "show_help_bubbles",
      "show_open_buttons", "show_sidebar_playlists", "show_pinned_albums", "show_pinned_artists",
      "show_liked_in_playlists", "show_recent_in_playlists", "show_recent_in_home", "show_favorites",
      "library_tabs_position", "library_tabs", "sidebar_order", "sidebar_playlists_order", "pins_hint_dismissed",
      "home_order", "home_hidden", "home_sizes", "home_heights", "hidden_buttons", "top_search_align",
      "show_sleep_timer", "show_whats_new_button", "show_theme_toggle",
      "mini_volume_layout", "blurred_backgrounds", "eco_mode", "visual_effects",
      // L'historique lui-même n'est pas un réglage : « Rétablir » ne l'efface pas.
      "search_history_size", "search_history_view", "now_playing_stage", "now_playing_backdrop", "now_playing_motion",
    ],
  },
  {
    // La sortie audio du serveur : sa carte son, son égaliseur.
    id: "output", icon: "material-symbols:speaker-outline-rounded", admin: true,
    labelKey: "settings.audio", hintKey: "settings.audio_hint", descKey: "server.settings_audio_desc",
  },
  {
    id: "network", icon: "material-symbols:cast-rounded",
    labelKey: "settings.network", hintKey: "settings.network_hint", descKey: "settings.network_desc",
    cles: ["auto_download_artist_images"],
  },
  {
    id: "online", icon: "material-symbols:podcasts-rounded",
    labelKey: "settings.online", hintKey: "server.settings_online_hint", descKey: "settings.online_desc",
    cles: ["podcasts", "podcast_country", "radios", "radio_country"],
  },
  {
    id: "remote", icon: "material-symbols:settings-remote-outline-rounded", admin: true,
    labelKey: "settings.remote", hintKey: "settings.remote_hint", descKey: "settings.remote_desc",
  },
  { id: "storage", icon: "material-symbols:database-outline-rounded", labelKey: "settings.storage", hintKey: "settings.storage_hint", descKey: "settings.storage_desc" },
  {
    id: "shortcuts", icon: "material-symbols:keyboard-outline-rounded",
    labelKey: "settings.shortcuts", hintKey: "settings.shortcuts_hint", descKey: "settings.shortcuts_desc",
    cles: ["shortcuts"],
  },

  // ─── Compte (le serveur) ───
  { id: "account", icon: "material-symbols:person-outline-rounded", labelKey: "server.my_account", hintKey: "server.settings_account_hint", descKey: "server.settings_account_desc", groupeKey: "server.settings_nav_account" },
  { id: "profils", icon: "material-symbols:group-outline-rounded", labelKey: "server.profiles", hintKey: "server.settings_profiles_hint", descKey: "server.settings_profiles_desc" },
  { id: "devices", icon: "material-symbols:devices-outline-rounded", labelKey: "server.devices", hintKey: "server.settings_devices_hint", descKey: "server.settings_devices_desc" },
  { id: "apps", icon: "material-symbols:smartphone-outline", labelKey: "server.mobile_apps", hintKey: "server.settings_apps_hint", descKey: "server.settings_apps_desc" },

  // ─── Serveur (administrateurs) ───
  { id: "server", icon: "material-symbols:dns-outline-rounded", admin: true, labelKey: "server.server", hintKey: "server.settings_server_hint", descKey: "server.settings_server_desc", groupeKey: "server.settings_nav_server" },
  { id: "users", icon: "material-symbols:manage-accounts-outline-rounded", admin: true, labelKey: "server.users", hintKey: "server.settings_users_hint", descKey: "server.settings_users_desc" },
  { id: "mail", icon: "material-symbols:mail-outline-rounded", admin: true, labelKey: "server.mail", hintKey: "server.settings_mail_hint", descKey: "server.settings_mail_desc" },
  { id: "backups", icon: "material-symbols:settings-backup-restore-rounded", admin: true, labelKey: "server.backups", hintKey: "server.settings_backups_hint", descKey: "server.settings_backups_desc" },
  // Fichiers convertis gardés pour les téléchargements, limite des conversions simultanées.
  { id: "transcode-cache", icon: "material-symbols:cached-rounded", admin: true, labelKey: "server.transcode_cache", hintKey: "server.settings_transcode_cache_hint", descKey: "server.settings_transcode_cache_desc" },

  // ─── Aide ───
  { id: "guide", icon: "material-symbols:school-outline-rounded", labelKey: "settings.guide", hintKey: "settings.guide_hint", descKey: "settings.guide_desc", groupeKey: "settings.nav_help" },
  { id: "about", icon: "material-symbols:info-outline-rounded", labelKey: "settings.about_short", hintKey: "settings.about_hint", descKey: "settings.about_desc" },
];

/** Les sections visibles : celles du serveur pour un administrateur seulement. */
export function visibleSections(isAdmin: boolean): SettingsSection[] {
  return settingsSections.filter((s) => isAdmin || !s.admin);
}
