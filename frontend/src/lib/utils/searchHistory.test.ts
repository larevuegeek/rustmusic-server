import { describe, expect, it } from "vitest";
import { forget, fromResult, historySize, parseHistory, remember, serializeHistory, type HistoryEntry } from "./searchHistory";

const e = (id: string, type = "album"): HistoryEntry => ({ type, id, title: `T${id}`, library: 1 });

describe("searchHistory", () => {
    it("met le dernier ouvert en tête, sans doublon, dans la limite", () => {
        let list: HistoryEntry[] = [];
        for (const id of ["1", "2", "3"]) list = remember(list, e(id), 2);
        expect(list.map((x) => x.id)).toEqual(["3", "2"]);
        list = remember(list, e("2"), 2);
        expect(list.map((x) => x.id)).toEqual(["2", "3"]);
        // Même identifiant, autre type : deux entrées.
        expect(remember(list, e("2", "artist"), 5)).toHaveLength(3);
        expect(remember(list, e("9"), 0)).toEqual([]);
    });

    it("retire une entrée", () => {
        expect(forget([e("1"), e("2")], e("1")).map((x) => x.id)).toEqual(["2"]);
    });

    it("lit un réglage abîmé sans erreur", () => {
        expect(parseHistory("pas du json")).toEqual([]);
        expect(parseHistory('{"a":1}')).toEqual([]);
        expect(parseHistory('[{"type":"album","id":"1","title":"A"},{"id":2},null]')).toHaveLength(1);
        expect(parseHistory(undefined)).toEqual([]);
    });

    it("tient dans la taille d'un réglage", () => {
        const long = Array.from({ length: 40 }, (_, i) => ({ ...e(String(i)), title: "x".repeat(300) }));
        const text = serializeHistory(long);
        expect(text.length).toBeLessThanOrEqual(8000);
        expect(parseHistory(text)[0].id).toBe("0");
    });

    it("garde les liens d'un résultat, sans les champs vides", () => {
        const r = fromResult({ id: "t1", result_type: "track", title: "One More Time", subtitle: "Daft Punk", thumbnail_path: null, path: "S:/1.flac", library_id: 1, artist_id: "la1", artist: "Daft Punk", album_id: "al1", album: "Discovery", year: 2001 });
        expect(r).toEqual({ type: "track", id: "t1", title: "One More Time", subtitle: "Daft Punk", path: "S:/1.flac", library: 1, artist_id: "la1", artist: "Daft Punk", album_id: "al1", album: "Discovery", year: 2001 });
    });

    it("nombre gardé : valeurs proposées seulement", () => {
        expect([historySize("0"), historySize("10"), historySize("7"), historySize(undefined)]).toEqual([0, 10, 5, 5]);
    });
});
