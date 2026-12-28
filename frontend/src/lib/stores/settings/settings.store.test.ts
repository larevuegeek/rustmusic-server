import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { settingsStore } from "./settings.store";

const answer = (valid: boolean) => new Response(JSON.stringify({ valid, data: {}, errors: valid ? {} : { x: "non" } }));

const classes = new Set<string>();
const classList = { toggle: (name: string, on: boolean) => void (on ? classes.add(name) : classes.delete(name)) };
beforeEach(() => void vi.stubGlobal("document", { cookie: "", documentElement: { dataset: {}, classList } }));
afterEach(() => vi.unstubAllGlobals());

describe("settingsStore", () => {
    it("refusé, le réglage reprend sa valeur", async () => {
        vi.stubGlobal("fetch", async () => answer(false));
        const saving = settingsStore.set("gapless", "false");
        expect(settingsStore.get("gapless")).toBe("false");
        expect(await saving).toBe(false);
        expect(settingsStore.get("gapless")).toBe("true");
    });

    it("le mode économe s'applique tout de suite, et s'annule si le serveur refuse", async () => {
        vi.stubGlobal("fetch", async () => answer(false));
        const saving = settingsStore.set("eco_mode", "true");
        expect(classes.has("eco")).toBe(true);
        await saving;
        expect(classes.has("eco")).toBe(false);
    });

    it("rechangé pendant l'envoi : le refus n'efface pas le dernier choix", async () => {
        const waiting: ((r: Response) => void)[] = [];
        vi.stubGlobal("fetch", () => new Promise<Response>((r) => waiting.push(r)));
        const first = settingsStore.set("listen_threshold", "50");
        const second = settingsStore.set("listen_threshold", "80");
        await vi.waitFor(() => expect(waiting).toHaveLength(2));
        waiting[1](answer(true));
        await second;
        waiting[0](answer(false));
        await first;
        expect(settingsStore.get("listen_threshold")).toBe("80");
    });
});
