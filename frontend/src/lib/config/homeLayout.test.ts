// Mêmes cas que RustMusic 0.5.3 (mapper/home/tests.rs, module layout).
import { describe, expect, it } from "vitest";

import {
    PRESETS,
    columns,
    drop,
    fromSpan,
    parseHeights,
    parseSizes,
    place,
    presetMatches,
    presetSizes,
    resizedHeight,
    rows,
    span,
    type Size,
    type Sizes,
    type Slot,
} from "./homeLayout";
import type { HomeWidget } from "./homeWidgets";

const ORDER: HomeWidget[] = ["resume", "for_you", "custom_mixes", "decades", "playlists", "genres", "recently_added", "recently_played"];

const preset = (key: string) => PRESETS.find((p) => p.key === key)!;
// Les tailles de « Équilibrée », qui mêle les largeurs.
const balanced = (): Sizes => presetSizes(preset("balanced"));
const sizes = (pairs: [HomeWidget, Size][]): Sizes => ({ ...balanced(), ...Object.fromEntries(pairs) });
const spans = (slots: Slot[]) => slots.map((s) => [s.kind === "block" ? s.key : "free", s.span]);

describe("grille de l'accueil", () => {
    it("les colonnes suivent la largeur du contenu", () => {
        expect([600, 900, 1500, 2200].map(columns)).toEqual([1, 2, 3, 4]);
        expect(span("XL", 3)).toBe(3);
        expect(span("L", 2)).toBe(2);
        expect(fromSpan(3, 3)).toBe("XL");
        expect(fromSpan(2, 4)).toBe("M");
    });

    it("les blocs sont rangés ligne par ligne, dans l'ordre", () => {
        const s = balanced();
        expect(spans(place(ORDER, s, 4, true)).slice(4, 6)).toEqual([["playlists", 3], ["genres", 1]]);
        // À 3 colonnes, « genres » est seul sur sa ligne : comblé, ou suivi d'un espace libre.
        expect(spans(place(ORDER, s, 3, true))).toContainEqual(["genres", 3]);
        const edit = spans(place(ORDER, s, 3, false));
        const at = edit.findIndex((c) => c[0] === "genres");
        expect(edit.slice(at, at + 2)).toEqual([["genres", 1], ["free", 2]]);
    });

    it("lâché dans un espace libre, un bloc en prend exactement la place", () => {
        const { order, sizes: s } = drop(ORDER, sizes([["resume", "L"]]), [], "for_you", { kind: "free", after: "resume" }, 4);
        expect(order.slice(0, 2)).toEqual(["resume", "for_you"]);
        expect(s.for_you).toBe("S");
    });

    it("lâché à côté d'une ligne pleine, le plus large cède une colonne", () => {
        const { order, sizes: s } = drop(ORDER, balanced(), [], "genres", { kind: "beside", target: "decades", before: false }, 4);
        expect(order.slice(2, 5)).toEqual(["custom_mixes", "decades", "genres"]);
        expect([s.custom_mixes, s.decades, s.genres]).toEqual(["S", "M", "S"]);
        // Ligne « S S S S » : rien ne cède, le bloc garde sa taille.
        const small = sizes([["for_you", "S"], ["custom_mixes", "S"], ["decades", "S"], ["playlists", "S"]]);
        const after = drop(ORDER, small, [], "genres", { kind: "beside", target: "custom_mixes", before: true }, 4).sizes;
        expect(after.genres).toBe("S");
        expect((["for_you", "custom_mixes", "decades", "playlists"] as const).every((k) => after[k] === "S")).toBe(true);
    });

    it("lâché entre deux lignes, un bloc prend toute la ligne", () => {
        const { order, sizes: s } = drop(ORDER, balanced(), [], "genres", { kind: "between", target: "resume", before: false }, 4);
        expect(order.slice(0, 2)).toEqual(["resume", "genres"]);
        expect(s.genres).toBe("XL");
    });

    it("seule la dernière cible compte : les tailles viennent du début du geste", () => {
        const start = balanced();
        drop(ORDER, start, [], "genres", { kind: "between", target: "resume", before: false }, 4);
        const a = drop(ORDER, start, [], "genres", { kind: "beside", target: "decades", before: false }, 4);
        const b = drop(ORDER, start, [], "genres", { kind: "beside", target: "decades", before: false }, 4);
        expect(a).toEqual(b);
    });

    it("une hauteur tirée s'aimante à celle d'un voisin", () => {
        expect(resizedHeight(400, 70, [480])).toBe(480);
        expect(resizedHeight(400, -500, [])).toBe(140);
        expect(resizedHeight(400, 33, [])).toBe(440);
    });

    it("des réglages abîmés donnent la disposition par défaut", () => {
        expect(parseSizes("x")).toEqual(parseSizes(null));
        expect(parseSizes('{"genres":"XXL","inconnu":"S","for_you":"S"}').for_you).toBe("S");
        expect(parseSizes('{"genres":"XXL"}').genres).toBe("XL");
        expect(parseHeights("x")).toEqual({});
        expect(parseHeights('{"resume":5,"genres":9000,"inconnu":300}')).toEqual({ genres: 2000, resume: 140 });
    });

    it("la disposition par défaut est « En bandes »", () => {
        expect(PRESETS[0].key).toBe("rows");
        expect(presetMatches(preset("rows"), ORDER, parseSizes(null), [])).toBe(true);
        expect(presetMatches(preset("balanced"), ORDER, parseSizes(null), [])).toBe(false);
        expect(presetMatches(preset("clean"), ORDER, parseSizes(null), [])).toBe(false);
    });

    it("« En bandes » : un bloc par ligne, rien de masqué", () => {
        const p = preset("rows");
        expect(p.hidden).toEqual([]);
        expect(p.order).toEqual(preset("balanced").order);
        expect(rows(ORDER, presetSizes(p), 4).every((r) => r.length === 1 && r[0].span === 4)).toBe(true);
    });

    it("une disposition enregistrée garde ses tailles", () => {
        expect(parseSizes(JSON.stringify(balanced()))).toEqual(balanced());
    });
});
