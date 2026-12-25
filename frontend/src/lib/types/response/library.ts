// Types des réponses de /api/libraries/* — miroirs des lignes de la 0.5
// (backend/src/query/, entity/library/).

export type Library = {
    id: number;
    profil_id: number;
    name: string;
    description: string | null;
    cover: string | null;
    total_tracks: number;
    total_albums: number;
    total_artists: number;
    is_default: boolean;
    created_at: string;
    updated_at: string | null;
};

export type LibraryDir = {
    id: string;
    library_id: number;
    path: string;
    name: string;
    is_active: boolean;
    total_files: number | null;
    total_size: number | null;
    last_scan_at: string | null;
    scan_status: string | null;
    scan_error: string | null;
};

export type TrackListRow = {
    id: string;
    path: string;
    filename: string;
    extension: string;
    size: number;
    status: string;
    is_available: boolean;
    title: string;
    artist_id: string | null;
    library_artist_id: string | null;
    album_id: string | null;
    artist: string | null;
    album: string | null;
    album_artist: string | null;
    year: string | null;
    genre: string | null;
    track_number: number | null;
    disc_number: number;
    duration: number | null;
    bitrate: number | null;
    bits_per_sample: number | null;
    sample_rate: number | null;
    channels: number | null;
    audio_format: string | null;
    thumbnail_path: string | null;
    play_count: number;
    last_played_at: string | null;
    rating: number | null;
    favorite: boolean;
    // Champs aussi servis par le serveur (query/track/track_list_row.rs), lus par
    // les colonnes au choix du tableau des morceaux (0.4, config/trackColumns).
    file_size?: number | null;
    mime_type?: string | null;
    /** Jeu complet des tags du fichier, en JSON (colonnes « tag: »). */
    tags?: string | null;
    extra_tags?: string | null;
    created_at?: string;
    updated_at?: string;
};

// GET /api/libraries/{id}/tracks/{track_id} — miroir de query/track/track_detail_row.rs.
export type TrackDetailRow = {
    id: string;
    library_id: number;
    path: string;
    filename: string;
    extension: string;
    size: number;
    status: string;
    is_available: boolean;
    error_message: string | null;
    title: string;
    artist: string | null;
    library_artist_id: string | null;
    album: string | null;
    album_id: string | null;
    album_artist: string | null;
    year: string | null;
    genre: string | null;
    track_number: number | null;
    disc_number: number;
    duration: number | null;
    bitrate: number | null;
    bits_per_sample: number | null;
    sample_rate: number | null;
    channels: number | null;
    audio_format: string | null;
    mime_type: string | null;
    file_size: number | null;
    cover_url: string | null;
    thumbnail_path: string | null;
    extra_tags: string | null;
    last_scanned_at?: string | null;
    play_count: number;
    last_played_at: string | null;
    rating: number | null;
    favorite: boolean;
    created_at: string;
    updated_at: string;
};

// GET /api/libraries/{id}/tracks/{track_id}/artists — query/artist/track_artist_row.rs.
export type TrackArtistRow = {
    artist_id: string;
    /** `null` : l'artiste n'est pas dans cette bibliothèque, son nom s'affiche sans lien. */
    library_artist_id: string | null;
    name: string;
};

/** Une combinaison de titres du panneau Filtres de l'onglet Morceaux (`GET /tracks/facets`). */
export type TrackCombo = {
    genre: string | null;
    /** 1990…, 0 = avant 1960. */
    decade: number | null;
    tier: "dsd" | "hires" | "cd" | "high" | "standard" | null;
    format: string | null;
    favorite: boolean;
    no_cover: boolean;
    tracks: number;
};

/** Panneau Filtres de la vue Artistes (`GET /artists/facets`) : les genres, puis les titres de
 *  chaque artiste par (genre — index dans `genres` —, décennie, niveau, format, titres). */
export type ArtistFacets = {
    genres: string[];
    artists: Record<string, ArtistCombo[]>;
};
export type ArtistCombo = [number | null, number | null, "dsd" | "hires" | "cd" | "high" | "standard" | null, string | null, number];

export type PaginatedTracks = {
    tracks: TrackListRow[];
    total: number;
};

export type LetterOffset = { letter: string; offset: number };

export type AlbumListRow = {
    id: string;
    library_id: number;
    title: string;
    album_type: string;
    artist_id: string | null;
    artist: string;
    year: number | null;
    genre: string | null;
    cover_url: string | null;
    total_tracks: number;
    total_duration: number;
    participation: boolean;
    max_bits: number | null;
    max_sample_rate: number | null;
    /** Ses titres par qualité : « rang|format|bits|fréquence|débit moyen|titres », séparés par « ; ». */
    qualities?: string;
    /** Album présent en plusieurs qualités : ses mini badges (posés par `AlbumVersions.groupAlbums`). */
    versions?: VersionBadge[];
    created_at: string;
};

// GET /api/libraries/versions — core/album_versions : les fichiers rapprochés titre par titre.
/** Teinte d'un niveau : or Hi-Res, violet DSD, vert sans perte, neutre avec perte. */
export type Tone = "dsd" | "hires" | "lossless" | "lossy";
export type VersionBadge = { tone: Tone; text: string };
export type Sound = {
    /** 6 DSD, 5 Hi-Res, 4 Qualité CD, 3 Haute qualité, 2 Standard. */
    rank: number;
    format: string;
    bits: number;
    rate: number;
    kbps: number;
};
/** Un des fichiers d'un titre ; `picked` : choisi pour ce titre seul. */
export type VersionFile = { id: string; path: string; album_id: string; key: string; sound: Sound; duration: number; size: number; picked: boolean };
/** Un titre présent dans plusieurs qualités, la meilleure d'abord ; `album` : son rang dans `albums`. */
export type SongVersions = { album: number; files: VersionFile[] };
/** Une qualité proposée pour tout l'album. */
export type AlbumOffer = { key: string; sound: Sound; tracks: number; size: number };
/** Un album réuni : sa fiche, et toutes celles qu'elle remplace (la sienne comprise). */
export type AlbumGroup = { main: string; cards: string[]; songs: number; duration: number; offers: AlbumOffer[]; choice: string | null };
export type AlbumVersionsData = { albums: AlbumGroup[]; songs: SongVersions[] };

export type AlbumDetailRow = AlbumListRow & {
    notes: string | null;
    thumbnail_path: string | null;
};

// GET …/albums/{id}/split : le découpage proposé quand l'album semble en contenir plusieurs.
export type AlbumSplitInfo = {
    verdict: "sure" | "no_year" | "same_year" | "unclear" | "one_artist";
    doubled: boolean;
    /** Identifiants des morceaux de chaque album proposé. */
    groups: string[][];
    /** Montrer le bandeau de la page album. */
    hint: boolean;
    /** Autres albums issus de la même séparation. */
    siblings: number;
};

// POST …/albums/{id}/split : l'album d'origine et les nouveaux.
export type AlbumSplitDone = { kept: string; created: string[] };

export type ArtistListRow = {
    id: string;
    name: string;
    total_albums: number;
    total_tracks: number;
    total_duration: number;
    thumbnail_path: string | null;
};

export type GenreView = {
    name: string;
    total_albums: number;
    total_tracks: number;
    covers: string[];
    top_artists: string[];
    last_played_at: string | null;
    /** Décennies où le genre a des titres (1990, 2000…). */
    decades?: number[];
    /** Niveaux de qualité de ses titres (filtres de la page Genres). */
    tiers?: ("dsd" | "hires" | "cd" | "high" | "standard")[];
    /** Formats de ses fichiers (FLAC, MP3…). */
    formats?: string[];
    /** Ses titres par (décennie, niveau, format, titres) : le compte exact d'une combinaison de filtres. */
    combos?: [number | null, "dsd" | "hires" | "cd" | "high" | "standard" | null, string | null, number][];
};

// GET /api/libraries/{id}/mix-genres : un genre assez varié pour faire un mix
// (le serveur sérialise les champs en français, comme la 0.4).
export type GenreMix = {
    nom: string;
    titres: number;
    artistes: number;
};

// POST /api/libraries/locate : où mène un morceau (fiche, artiste, album).
export type TrackLocation = {
    path: string;
    library_id: number;
    library_track_id: string;
    artist_id: string | null;
    library_album_id: string | null;
};

export type ComposerView = {
    name: string;
    total_albums: number;
    total_tracks: number;
    total_duration: number;
    thumbnail_path: string | null;
    artist_id: string | null;
};

export type FolderPreview = {
    covers: string[];
    track_count: number;
    album_count: number;
    best_format: string | null;
    best_bits: number | null;
    best_rate: number | null;
};

export type DirEntry = {
    name: string;
    path: string;
    is_dir: boolean;
    size: number;
    extension: string | null;
    title: string | null;
    artist: string | null;
    duration: number | null;
    thumbnail_path: string | null;
    track_id: string | null;
    preview: FolderPreview | null;
};

export type SearchResult = {
    id: string;
    result_type: "track" | "album" | "artist" | "playlist" | string;
    title: string;
    subtitle: string | null;
    thumbnail_path: string | null;
    path: string | null;
    library_id: number | null;
    /** Morceau ou album : l'artiste (identifiant de sa page), l'album et l'année, pour les liens. */
    artist_id?: string | null;
    artist?: string | null;
    album_id?: string | null;
    album?: string | null;
    year?: number | null;
};

export type LibraryPin = {
    kind: "album" | "artist" | string;
    id: string;
    title: string;
    subtitle: string | null;
    cover: string | null;
};

export type LibraryStats = {
    total_tracks: number;
    total_albums: number;
    total_artists: number;
    total_genres: number;
    total_duration_sec: number;
    total_size_bytes: number;
    avg_bitrate: number;
    total_play_count: number;
    formats: { name: string; count: number }[];
    top_genres: { name: string; count: number }[];
    top_artists: { name: string; count: number; play_count?: number }[];
    top_played: { title: string; artist: string | null; play_count: number; thumbnail_path?: string | null }[];
    quality_hires: number;
    quality_lossless: number;
    quality_lossy: number;
};

// GET /api/libraries/tasks : dernier événement de chaque tâche.
export type LibraryTasks = {
    running: boolean;
    "import-start"?: { library_id: number; directory: string };
    "import-listing"?: { library_id: number; directory: string; found: number };
    "import-progress"?: { library_id: number; current: number; total: number; percent: number; file_name: string };
    "import-complete"?: { library_id: number; total: number; skipped: number; cancelled: boolean };
    "rescan-start"?: { library_id: number; library_name: string };
    "rescan-progress"?: { library_id: number; current: number; total: number; directory: string; file_name: string };
    "rescan-complete"?: { library_id: number; cancelled: boolean };
    "album-cover-progress"?: { current: number; total: number; name: string };
    "artist-image-progress"?: { current: number; total: number; name: string };
    "batch-progress"?: { job_id: string; done: number; total: number; failed: number; current: string };
    "batch-done"?: { job_id: string; total: number; succeeded: number; cancelled: boolean };
    "library-dirs-unavailable"?: unknown;
    /** Vérification des artistes multiples : `decision` vide = nom en cours de recherche. */
    "artist-check-progress"?: { done: number; total: number; name: string; decision: string; parts: string[]; images?: Record<string, string> };
    "artist-check-done"?: { run_id: number | null; error: string | null };
};
