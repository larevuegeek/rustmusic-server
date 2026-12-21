import { describe, expect, it } from "vitest";

import { pluralKey } from "$lib/i18n/plural";
import ru from "$lib/i18n/locales/ru.json";
import fr from "$lib/i18n/locales/fr.json";
import en from "$lib/i18n/locales/en.json";
import { SERVER_STRINGS } from "$lib/i18n/server";

type Tree = Record<string, unknown>;

function lookup(tree: Tree, key: string): string | undefined {
    const value = key.split(".").reduce<unknown>((node, part) => (node && typeof node === "object" ? (node as Tree)[part] : undefined), tree);
    return typeof value === "string" ? value : undefined;
}

/** Le texte de `n` comme `$tc`, sur un dictionnaire donné. */
function count(lang: string, tree: Tree, n: number, one: string, other: string, zeroIsOne = false): string {
    const key = pluralKey(lang, n, one, other, (k) => lookup(tree, k) !== undefined, zeroIsOne);
    return (lookup(tree, key) ?? key).replaceAll("{n}", String(n));
}

describe("pluralKey", () => {
    const all = () => true;
    const none = () => false;

    it("russe : one pour 1 et 21, few pour 3 et 22, many pour 0, 5 et 11", () => {
        const key = (n: number) => pluralKey("ru", n, "a_one", "a_n", all);
        expect(key(1)).toBe("a_one");
        expect(key(21)).toBe("a_n_one");
        expect(key(3)).toBe("a_n_few");
        expect(key(22)).toBe("a_n_few");
        expect(key(0)).toBe("a_n_many");
        expect(key(5)).toBe("a_n_many");
        expect(key(11)).toBe("a_n_many");
    });

    it("russe sans formes propres : one, sinon other", () => {
        const key = (n: number) => pluralKey("ru", n, "a_one", "a_n", none);
        expect(key(21)).toBe("a_one");
        expect(key(3)).toBe("a_n");
        expect(key(5)).toBe("a_n");
    });

    it("les autres langues : singulier pour 1 seulement, comme avant", () => {
        for (const lang of ["fr", "en", "es", "de", "it"]) {
            expect(pluralKey(lang, 1, "a_one", "a_n", all)).toBe("a_one");
            for (const n of [0, 2, 3, 5, 11, 21, 22]) expect(pluralKey(lang, n, "a_one", "a_n", all)).toBe("a_n");
        }
    });

    it("zeroIsOne garde 0 au singulier hors russe (anciens `n > 1`)", () => {
        expect(pluralKey("fr", 0, "a_one", "a_n", all, true)).toBe("a_one");
        expect(pluralKey("en", 2, "a_one", "a_n", all, true)).toBe("a_n");
        expect(pluralKey("ru", 0, "a_one", "a_n", all, true)).toBe("a_n_many");
    });
});

describe("textes comptés du dictionnaire russe", () => {
    const tree = ru as Tree;

    it("trois formes avec le nombre", () => {
        const tracks = (n: number) => count("ru", tree, n, "home.track_one", "home.tracks_n");
        expect(tracks(1)).toBe("1 трек");
        expect(tracks(21)).toBe("21 трек");
        expect(tracks(3)).toBe("3 трека");
        expect(tracks(22)).toBe("22 трека");
        expect(tracks(0)).toBe("0 треков");
        expect(tracks(5)).toBe("5 треков");
        expect(tracks(11)).toBe("11 треков");
    });

    it("mot seul après le nombre", () => {
        const albums = (n: number) => count("ru", tree, n, "library_head.albums_one", "library_head.albums_n");
        expect(albums(21)).toBe("альбом");
        expect(albums(24)).toBe("альбома");
        expect(albums(25)).toBe("альбомов");
    });

    it("libellés propres au serveur", () => {
        const folders = (n: number) => count("ru", SERVER_STRINGS.ru as Tree, n, "server.install_folder", "server.install_folders").replaceAll("{count}", String(n));
        expect(folders(1)).toBe("1 папка");
        expect(folders(2)).toBe("2 папки");
        expect(folders(7)).toBe("7 папок");
    });

    it("1 seul garde sa phrase, 21 prend la forme générale", () => {
        expect(count("ru", tree, 1, "album_split.subtitle_one", "album_split.subtitle_n")).toBe(lookup(tree, "album_split.subtitle_one"));
        expect(count("ru", tree, 21, "album_split.subtitle_one", "album_split.subtitle_n")).toContain("(21)");
    });

    it("les autres langues ne changent pas", () => {
        expect(count("en", en as Tree, 1, "home.track_one", "home.tracks_n")).toBe("1 track");
        expect(count("en", en as Tree, 21, "home.track_one", "home.tracks_n")).toBe("21 tracks");
        expect(count("fr", fr as Tree, 0, "library_head.tracks_one", "library_head.tracks_n")).toBe("titres");
    });

    it("aucune forme russe ne laisse {n} en place", () => {
        let checked = 0;
        for (const [section, keys] of Object.entries(tree)) {
            if (!keys || typeof keys !== "object") continue;
            for (const key of Object.keys(keys).filter((k) => k.endsWith("_one"))) {
                const base = key.slice(0, -"_one".length);
                const other = [`${base}_n`, `${base}s_n`, `${base}_many`].find((k) => k in keys);
                if (!other) continue;
                for (const n of [1, 2, 5, 11, 21, 22, 25, 101]) {
                    const shown = count("ru", tree, n, `${section}.${key}`, `${section}.${other}`);
                    expect(shown, `${section}.${key} (${n})`).not.toContain("{n}");
                    checked++;
                }
            }
        }
        expect(checked).toBeGreaterThan(400);
    });
});
