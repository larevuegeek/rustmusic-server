// Avatars en icône d'un profil (mêmes identifiants que le serveur : validator/profil).
// Tracés au trait, 24 × 24, dessinés en `currentColor`.
export const PROFIL_ICONS: Record<string, string> = {
    casque: '<path d="M4 15v-3a8 8 0 0 1 16 0v3"/><rect x="3" y="14" width="5" height="7" rx="1.6"/><rect x="16" y="14" width="5" height="7" rx="1.6"/>',
    vinyle: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="3"/><path d="M12 12h.01"/>',
    note: '<path d="M9 18V5l11-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="17" cy="16" r="3"/>',
    micro: '<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5 11a7 7 0 0 0 14 0M12 18v3"/>',
    piano: '<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M9 12v7M15 12v7"/><path d="M7.5 5v7h3V5M13.5 5v7h3V5"/>',
    cassette: '<rect x="2" y="5" width="20" height="14" rx="2"/><circle cx="8" cy="11" r="2"/><circle cx="16" cy="11" r="2"/><path d="M10 11h4M7 19l2-3h6l2 3"/>',
    enceinte: '<rect x="5" y="2" width="14" height="20" rx="2.5"/><circle cx="12" cy="14" r="4"/><path d="M12 6.5h.01"/>',
    onde: '<path d="M4 10v4M8 6v12M12 9v6M16 4v16M20 10v4"/>',
    radio: '<rect x="3" y="8" width="18" height="12" rx="2"/><path d="M7 8l9-5"/><circle cx="15" cy="14" r="3"/><path d="M6.5 12.5h3M6.5 15.5h3"/>',
    etoile: '<path d="M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1-4.4-4.3 6.1-.9z"/>',
    lune: '<path d="M20 14.5A8.5 8.5 0 1 1 9.5 4a7 7 0 0 0 10.5 10.5z"/>',
};

export const PROFIL_ICON_IDS = Object.keys(PROFIL_ICONS);

/** Les couleurs proposées pour un profil. */
export const PROFIL_COLORS = ["#22c55e", "#8b5cf6", "#0284c7", "#d97706", "#e11d48", "#6366f1", "#65a30d", "#ea580c", "#db2777", "#0d9488"];
