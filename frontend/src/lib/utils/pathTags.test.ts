import { describe, expect, it } from "vitest";
import { guessTagsFromPath } from "./pathTags";

describe("guessTagsFromPath", () => {
    it("lit artiste, année, album, piste et titre d'une arborescence classique", () => {
        expect(guessTagsFromPath("S:\\Mp3 - 320 kbits\\Midnight oil\\1997 - 20.000 Watt R.S.L\\04 - White Skin Black Heart.mp3", ["S:\\Mp3 - 320 kbits"])).toEqual({
            artist: "Midnight oil",
            album_artist: "Midnight oil",
            album: "20.000 Watt R.S.L",
            year: "1997",
            track_number: "4",
            title: "White Skin Black Heart",
        });
    });

    it("ne prend pas la racine de la bibliothèque pour un artiste", () => {
        const g = guessTagsFromPath("/music/Diesel and Dust/01 Beds Are Burning.flac", ["/music/"]);
        expect(g).toEqual({ album: "Diesel and Dust", track_number: "1", title: "Beds Are Burning" });
    });

    it("comprend « Artiste - Album (Année) », les disques et « 1-04 »", () => {
        expect(guessTagsFromPath("/m/Pink Floyd - The Wall (1979)/CD2/2-03_Comfortably_Numb.flac", ["/m"])).toEqual({
            artist: "Pink Floyd",
            album_artist: "Pink Floyd",
            album: "The Wall",
            year: "1979",
            disc_number: "2",
            track_number: "3",
            title: "Comfortably Numb",
        });
    });

    it("garde l'artiste du nom de fichier dans une compilation", () => {
        const g = guessTagsFromPath("/m/Various/[2001] Hits/07. Daft Punk - One More Time.mp3", ["/m"]);
        expect(g).toMatchObject({ album: "Hits", year: "2001", album_artist: "Various", artist: "Daft Punk", track_number: "7", title: "One More Time" });
    });

    it("efface l'artiste du dossier répété dans le nom", () => {
        const g = guessTagsFromPath("/m/Muse/Absolution/03 - Muse - Time Is Running Out.mp3", ["/m"]);
        expect(g).toMatchObject({ artist: "Muse", title: "Time Is Running Out", track_number: "3" });
    });

    it("sans racine, ignore le lecteur", () => {
        expect(guessTagsFromPath("D:\\Album\\Titre.mp3")).toEqual({ album: "Album", title: "Titre" });
    });
});
