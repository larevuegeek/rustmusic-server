// Types des réponses de /api/playlists — miroirs de backend/src/entity/playlist/.

export type Playlist = {
    id: number;
    profil_id: number;
    name: string;
    description: string | null;
    color: string;
    icon: string;
    cover: string | null;
    track_count: number;
    duration: number;
    position: number;
    is_smart: boolean;
    is_mix: boolean;
    pinned: boolean;
    auto_export?: boolean;
    created_at?: string;
    updated_at?: string | null;
};

// Un élément de playlist (GET /api/playlists/{id}/items).
export type PlaylistItem = {
    playlist_item_id: number;
    playlist_id: number;
    sort_index: number;
    library_track_id: string;
    title: string | null;
    duration: number | null;
};

// Champs et opérateurs des règles (GET /api/playlists/smart/vocabulary).
export type FieldKind = "text" | "number" | "date" | "bool";

export type RuleVocabulary = {
    fields: { key: string; label: string; kind: FieldKind }[];
    operators: Record<string, { key: string; label: string; arity: number }[]>;
};

export type RuleValue = string | number | [number, number] | null;

export type Rule = { field: string; op: string; value?: RuleValue };
export type RuleGroup = { match: "all" | "any"; rules: (Rule | RuleGroup)[] };

export type SmartRules = RuleGroup & {
    limit?: { count: number | null; sort: string | null; desc: boolean } | null;
};

// GET /api/playback/recent — miroir de query/recent/recent_file_list_row.rs :
// l'écoute, plus les tags du cache à plat (comme la 0.4).
export type RecentFile = {
    id: number;
    library_cache_id: number | null;
    path: string;
    last_played_at: string;
    last_position: number;
    play_count: number;
    title: string | null;
    artist: string | null;
    album: string | null;
    album_artist: string | null;
    year: string | null;
    genre: string | null;
    duration: number | null;
    thumbnail_path: string | null;
    liked: boolean;
};

// GET /api/libraries/sidebar/covers : les pochettes d'une collection
// (`playlist:<id>`, `liked`, `recent`).
export type CollectionCovers = { key: string; covers: string[] };
