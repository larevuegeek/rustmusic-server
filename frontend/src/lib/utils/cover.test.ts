import { describe, expect, it } from "vitest";

import { coverUrl } from "$lib/utils/cover";

describe("coverUrl", () => {
    it("null sans chemin", () => {
        expect(coverUrl(null)).toBeNull();
        expect(coverUrl(undefined)).toBeNull();
        expect(coverUrl("")).toBeNull();
    });

    it("vignette par défaut, chemin encodé", () => {
        expect(coverUrl("ab/cd ef&1.jpg")).toBe("/api/covers?path=ab%2Fcd%20ef%261.jpg&size=thumb");
    });

    it("pleine taille sans paramètre size", () => {
        expect(coverUrl("a.jpg", "full")).toBe("/api/covers?path=a.jpg");
    });

    it("version floue", () => {
        expect(coverUrl("a.jpg", "blur")).toBe("/api/covers?path=a.jpg&size=blur");
    });

    it("paramètres en plus, encodés", () => {
        expect(coverUrl("a.jpg", "thumb", { v: 3, tag: "x y" })).toBe("/api/covers?path=a.jpg&size=thumb&v=3&tag=x%20y");
    });
});
