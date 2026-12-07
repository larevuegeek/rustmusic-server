import { describe, expect, it } from "vitest";
import cargoToml from "../../../../backend/Cargo.toml?raw";
import { APP_VERSION, WHATS_NEW_VERSION, slidesFor } from "./whatsNew";

describe("version de l'interface", () => {
    it("vient du Cargo.toml du serveur", () => {
        expect(APP_VERSION).toMatch(/^\d+\.\d+\.\d+/);
        expect(cargoToml).toContain(`version = "${APP_VERSION}"`);
    });
    it("présente les nouveautés de la dernière version qui en a", () => {
        expect(slidesFor(WHATS_NEW_VERSION).length).toBeGreaterThan(0);
    });
});
