import { hue } from "$lib/utils/text";
import { isDated, decadeOf, shortDecade, decadeHue } from "$lib/utils/period";
import type { SourceMix } from "$lib/stores/mix/mix.store";
import type { AlbumListRow, GenreMix } from "$lib/types/response/library";
import type { Playlist } from "$lib/types/response/playlist";

// Les mix proposés (repris de la 0.4, config/mixes) : ce qu'on tire, et comment
// on le présente. Toutes les sortes existent côté serveur (GET /mix?kind=…).

/** Un mix à afficher. */
export type SpecMix = {
    cle: string;
    type: string;
    nom: string;
    aide: string;
    /** Teinte de la carte quand il n'y a pas de pochette. */
    h: number;
    source: SourceMix;
    /** Mix de décennie : « Années » et « 80 ». */
    pre?: string;
    court?: string;
    /** Mix créé : la playlist auto qui le porte. */
    playlist?: Playlist;
};

type T = (key: string, params?: Record<string, string | number>) => string;

// En dessous, un genre ou une décennie ne fait pas un mix.
export const MIN_TITRES_MIX = 10;

const specGenre = (g: GenreMix, t: T, type: string): SpecMix => ({
    cle: `genre:${g.nom.toLowerCase()}`,
    type,
    nom: g.nom,
    aide: t("mix_view.genre_desc", { n: g.artistes }),
    h: hue(g.nom.toLowerCase()),
    source: { kind: "genre", genre: g.nom },
});

/** « Pour vous » : deux genres du jour (ils tournent parmi les plus fournis), les oubliés, le Hi-Res. */
export function mixesForYou(genres: GenreMix[], hires: number, t: T, slots = 4): SpecMix[] {
    if (genres.length === 0) return [];
    const rotating = genres.slice(0, 8);
    const day = Math.floor(Date.now() / 86_400_000);
    // Deux mix du jour, davantage quand la grille a plus de places (grand écran)
    const fixed = 1 + (hires > 0 ? 1 : 0);
    const count = Math.min(rotating.length, Math.max(2, slots - fixed));
    const chosen = Array.from({ length: count }, (_, i) => rotating[(day + i) % rotating.length]);
    const list: SpecMix[] = chosen.map((g) => specGenre(g, t, t("home.mix_of_day")));
    // Libellés courts sur la pochette, l'explication entière en info-bulle.
    list.push({ cle: "oublies", type: t("home.rediscover"), nom: t("home.forgotten"), aide: t("home.forgotten_kind"), h: 200, source: { kind: "oublies" } });
    if (hires > 0) list.push({ cle: "hires", type: t("home.studio_quality"), nom: "Hi-Res", aide: t("home.hires_kind"), h: 150, source: { kind: "hires" } });
    return list;
}

/** Un mix par genre assez varié (le serveur a déjà écarté les autres), les plus fournis d'abord. */
export function mixGenres(genres: GenreMix[], t: T): SpecMix[] {
    return genres.map((g) => specGenre(g, t, t("mix_view.genre_kind")));
}

/** Une décennie par tranche d'albums datés : « 80 » avant 2000, « 2010 » après. */
export function decadeMixes(albums: AlbumListRow[], t: T): SpecMix[] {
    const tracksPer = new Map<number, number>();
    for (const a of albums) {
        if (!isDated(a.year)) continue;
        const d = decadeOf(a.year);
        tracksPer.set(d, (tracksPer.get(d) ?? 0) + (a.total_tracks ?? 0));
    }
    return [...tracksPer.entries()]
        .filter(([, n]) => n >= MIN_TITRES_MIX)
        .sort(([a], [b]) => a - b)
        .map(([d]) => {
            const court = shortDecade(d);
            return {
                cle: `decennie:${d}`,
                type: t("home.decade_pre"),
                nom: t("home.decade_name", { d: court }),
                aide: t("home.decade_kind", { a: d, b: d + 9 }),
                h: decadeHue(d),
                source: { kind: "decennie", decennie: d },
                pre: t("home.decade_pre"),
                court: t("home.decade_short", { d: court }),
            };
        });
}

/** Les mix créés : des playlists auto marquées « mix ». */
export function createdMixes(playlists: Playlist[], t: T): SpecMix[] {
    return playlists
        .filter((p) => p.is_mix)
        .map((p) => ({
            cle: `perso:${p.id}`,
            type: t("mix_view.custom_kind"),
            nom: p.name,
            aide: p.name,
            h: hue(p.name),
            source: { playlistId: p.id },
            playlist: p,
        }));
}

/** Le mix d'une clé (fiche d'un mix) : « Pour vous » d'abord, pour garder le type sous lequel il a été ouvert. */
export function findMix(cle: string, genres: GenreMix[], albums: AlbumListRow[], hires: number, playlists: Playlist[], t: T): SpecMix | null {
    const tous = [...mixesForYou(genres, hires, t), ...createdMixes(playlists, t), ...mixGenres(genres, t), ...decadeMixes(albums, t)];
    return tous.find((m) => m.cle === cle) ?? null;
}
