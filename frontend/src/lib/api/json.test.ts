import { get } from "svelte/store";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { sendJson } from "$lib/api/json";
import { lang, t } from "$lib/i18n/i18n";
import { activeProfil } from "$lib/stores/profil/profil.store";

// sendJson passe par apiFetch (en-têtes CSRF et profil, renouvellement de session
// sur un 401) : un faux `fetch` en troisième argument remplace le réseau.
// Les corps d'erreur ne portent qu'un `message` : un `code` d'erreur traduit côté
// interface relèverait d'un autre test.

type Call = { url: string; init: RequestInit };

function jsonResponse(status: number, body: unknown): Response {
    return new Response(JSON.stringify(body), { status, headers: { "Content-Type": "application/json" } });
}

function textResponse(status: number, body: string): Response {
    return new Response(body, { status, headers: { "Content-Type": "text/plain" } });
}

/** Un `fetch` qui renvoie les réponses données dans l'ordre et retient les appels. */
function fakeFetch(...responses: (Response | Error)[]) {
    const calls: Call[] = [];
    const fn = vi.fn(async (input: RequestInfo | URL, init: RequestInit = {}) => {
        calls.push({ url: String(input), init });
        const next = responses.shift();
        if (next === undefined) throw new Error("appel inattendu");
        if (next instanceof Error) throw next;
        return next;
    });
    return { fn: fn as unknown as typeof fetch, calls };
}

const msg = (key: string) => get(t)(key);
const header = (call: Call, name: string) => new Headers(call.init.headers).get(name);

beforeEach(() => {
    // Les méthodes d'écriture lisent le cookie CSRF : un `document` minimal suffit.
    vi.stubGlobal("document", { cookie: "theme=dark; csrf_token=jeton%2B1", documentElement: {} });
});

afterEach(() => {
    vi.unstubAllGlobals();
    activeProfil.set(null);
    lang.set("fr");
});

describe("sendJson : succès", () => {
    it("GET 200 : renvoie l'enveloppe JSON du serveur", async () => {
        const body = { valid: true, data: { id: 1, name: "Rock" }, errors: [] };
        const { fn, calls } = fakeFetch(jsonResponse(200, body));

        const outcome = await sendJson<{ id: number; name: string }>("/api/genres/1", "GET", undefined, fn);

        expect(outcome).toEqual({ result: body, error: null });
        expect(calls).toHaveLength(1);
        expect(calls[0].url).toBe("/api/genres/1");
        expect(calls[0].init.method).toBe("GET");
        expect(calls[0].init.body).toBeUndefined();
        expect(header(calls[0], "Content-Type")).toBeNull();
        expect(header(calls[0], "X-CSRF-Token")).toBeNull();
    });

    it("POST : corps JSON, Content-Type et jeton CSRF", async () => {
        const { fn, calls } = fakeFetch(jsonResponse(200, { valid: true, data: null, errors: [] }));

        await sendJson("/api/playlists", "POST", { name: "Été" }, fn);

        expect(calls[0].init.method).toBe("POST");
        expect(calls[0].init.body).toBe(JSON.stringify({ name: "Été" }));
        expect(header(calls[0], "Content-Type")).toBe("application/json");
        expect(header(calls[0], "X-CSRF-Token")).toBe("jeton+1");
    });

    it("FormData : envoyé tel quel, sans Content-Type imposé", async () => {
        const { fn, calls } = fakeFetch(jsonResponse(200, { valid: true, data: null, errors: [] }));
        const form = new FormData();
        form.append("file", new Blob(["x"]), "a.jpg");

        await sendJson("/api/upload", "PUT", form, fn);

        expect(calls[0].init.body).toBe(form);
        expect(header(calls[0], "Content-Type")).toBeNull();
    });

    it("envoie le profil d'écoute actif", async () => {
        activeProfil.set(7);
        const { fn, calls } = fakeFetch(jsonResponse(200, { valid: true, data: null, errors: [] }));

        await sendJson("/api/libraries", "GET", undefined, fn);

        expect(header(calls[0], "X-Profil-Id")).toBe("7");
    });

    it("réponse invalide (valid: false) : rendue comme résultat, pas comme erreur", async () => {
        const body = { valid: false, data: null, errors: [{ field: "name", message: "obligatoire" }] };
        const { fn } = fakeFetch(jsonResponse(200, body));

        const outcome = await sendJson("/api/playlists", "POST", {}, fn);

        expect(outcome.error).toBeNull();
        expect(outcome.result).toEqual(body);
    });
});

describe("sendJson : erreurs", () => {
    it("403 : action non autorisée", async () => {
        const { fn } = fakeFetch(jsonResponse(403, { error: "forbidden", message: "Interdit" }));

        const outcome = await sendJson("/api/users", "DELETE", undefined, fn);

        expect(outcome.result).toBeNull();
        expect(outcome.error).toBe(msg("msg.action_non_autorisee"));
    });

    it("409 avec { message } : le message du serveur s'affiche", async () => {
        const { fn } = fakeFetch(jsonResponse(409, { message: "Ce nom est déjà pris." }));

        const outcome = await sendJson("/api/playlists", "POST", { name: "x" }, fn);

        expect(outcome.result).toBeNull();
        expect(outcome.error).toBe("Ce nom est déjà pris.");
    });

    it.each([400, 404, 503])("%i avec { message } : le message du serveur s'affiche", async (status) => {
        const { fn } = fakeFetch(jsonResponse(status, { message: `refus ${status}` }));

        const outcome = await sendJson("/api/x", "GET", undefined, fn);

        expect(outcome).toEqual({ result: null, error: `refus ${status}` });
    });

    it("409 sans message lisible : message générique", async () => {
        for (const res of [textResponse(409, "<html>conflit</html>"), jsonResponse(409, { message: "   " }), textResponse(409, "")]) {
            const { fn } = fakeFetch(res);
            const outcome = await sendJson("/api/x", "GET", undefined, fn);
            expect(outcome.result).toBeNull();
            expect(outcome.error).toBe(msg("msg.le_serveur_ne_repond_pas_reessayez_dans"));
        }
    });

    it("500 : l'opération a échoué, sans le texte brut du serveur", async () => {
        const { fn } = fakeFetch(jsonResponse(500, { error: "internal", message: "panic at src/lib.rs:42" }));

        const outcome = await sendJson("/api/x", "GET", undefined, fn);

        expect(outcome.result).toBeNull();
        expect(outcome.error).toBe(msg("errors.generic_500"));
        expect(outcome.error).not.toContain("panic");
    });

    it("502 d'un proxy, sans corps JSON : le serveur ne répond pas", async () => {
        const { fn } = fakeFetch(textResponse(502, "<html>Bad Gateway</html>"));

        const outcome = await sendJson("/api/x", "GET", undefined, fn);

        expect(outcome.error).toBe(msg("msg.le_serveur_ne_repond_pas_reessayez_dans"));
    });

    it("refus codé : traduit dans la langue choisie", async () => {
        lang.set("en");
        const { fn } = fakeFetch(jsonResponse(409, { error: "conflict", code: "lyrics_write_refused", message: "Écriture impossible : a.lrc" }));

        const outcome = await sendJson("/api/x", "POST", {}, fn);

        expect(outcome.error).toBe(msg("errors.lyrics_write_refused"));
        expect(outcome.error).not.toContain("Écriture");
    });

    it("refus sans code hors du français : intitulé traduit, détail du serveur entre parenthèses", async () => {
        lang.set("en");
        const { fn } = fakeFetch(jsonResponse(404, { message: "Sauvegarde introuvable." }));

        const outcome = await sendJson("/api/x", "GET", undefined, fn);

        expect(outcome.error).toBe(`${msg("errors.generic_404")} (Sauvegarde introuvable.)`);
    });

    it("serveur injoignable : impossible de contacter le serveur", async () => {
        const { fn } = fakeFetch(new TypeError("Failed to fetch"));

        const outcome = await sendJson("/api/x", "GET", undefined, fn);

        expect(outcome).toEqual({ result: null, error: msg("msg.impossible_de_contacter_le_serveur") });
    });

    it("200 dont le corps n'est pas du JSON : une erreur, jamais une exception", async () => {
        const { fn } = fakeFetch(textResponse(200, "<!doctype html><title>proxy</title>"));

        const outcome = await sendJson("/api/x", "GET", undefined, fn);

        expect(outcome.result).toBeNull();
        expect(typeof outcome.error).toBe("string");
        expect(outcome.error).not.toBe("");
    });
});

describe("sendJson : session expirée", () => {
    it("401 : renouvelle la session puis rejoue la requête", async () => {
        const body = { valid: true, data: 1, errors: [] };
        const { fn, calls } = fakeFetch(jsonResponse(401, {}), jsonResponse(200, {}), jsonResponse(200, body));

        const outcome = await sendJson<number>("/api/me", "GET", undefined, fn);

        expect(outcome).toEqual({ result: body, error: null });
        expect(calls.map((c) => `${c.init.method} ${c.url}`)).toEqual(["GET /api/me", "POST /api/auth/refresh", "GET /api/me"]);
        expect(header(calls[1], "X-CSRF-Token")).toBe("jeton+1");
    });

    it("401 et renouvellement refusé : pas de nouvel essai, message générique", async () => {
        const { fn, calls } = fakeFetch(jsonResponse(401, {}), jsonResponse(401, {}));

        const outcome = await sendJson("/api/me", "GET", undefined, fn);

        expect(calls).toHaveLength(2);
        expect(outcome.result).toBeNull();
        expect(outcome.error).toBe(msg("msg.le_serveur_ne_repond_pas_reessayez_dans"));
    });

    it("401 sur la connexion : une réponse, pas une session à renouveler", async () => {
        const { fn, calls } = fakeFetch(jsonResponse(401, { message: "Identifiants invalides" }));

        const outcome = await sendJson("/api/auth/login", "POST", { login: "a", password: "b" }, fn);

        expect(calls).toHaveLength(1);
        expect(outcome.result).toBeNull();
        expect(typeof outcome.error).toBe("string");
    });
});

describe("sendJson : erreurs codées", () => {
    it("409 avec un code connu : le texte de la langue choisie", async () => {
        lang.set("en");
        const body = { error: "conflict", code: "library_scan_running", message: "Une analyse de bibliothèque est déjà en cours." };
        const { fn } = fakeFetch(jsonResponse(409, body));

        const outcome = await sendJson("/api/libraries/1/scan", "POST", undefined, fn);

        expect(outcome).toEqual({ result: null, error: "A library scan is already running." });
    });

    it("code inconnu : intitulé traduit, puis le message français du serveur", async () => {
        lang.set("de");
        const { fn } = fakeFetch(jsonResponse(400, { error: "bad_request", code: "nouveau_code", message: "Refus inédit." }));

        const outcome = await sendJson("/api/x", "POST", {}, fn);

        expect(outcome).toEqual({ result: null, error: `${msg("errors.generic_400")} (Refus inédit.)` });
    });

    it("code inconnu en français : le message du serveur seul", async () => {
        const { fn } = fakeFetch(jsonResponse(400, { error: "bad_request", code: "nouveau_code", message: "Refus inédit." }));

        const outcome = await sendJson("/api/x", "POST", {}, fn);

        expect(outcome).toEqual({ result: null, error: "Refus inédit." });
    });

    it("500 codé ou non : toujours le message générique", async () => {
        const { fn } = fakeFetch(jsonResponse(500, { error: "internal_error", code: "library_scan_running", message: "x" }));

        const outcome = await sendJson("/api/x", "GET", undefined, fn);

        expect(outcome.error).toBe(msg("errors.generic_500"));
    });

    it("formulaire refusé : les champs codés traduits, les autres intacts", async () => {
        lang.set("it");
        const body = {
            valid: false,
            data: null,
            errors: { password: "Mot de passe incorrect.", smtp: "Échec de l'envoi : timeout", name: "Nom ?" },
            codes: { password: "password_incorrect", name: "code_inconnu" },
        };
        const { fn } = fakeFetch(jsonResponse(200, body));

        const outcome = await sendJson("/api/admin/server/reset", "POST", {}, fn);

        expect(outcome.error).toBeNull();
        expect(outcome.result?.valid).toBe(false);
        expect(outcome.result?.errors).toEqual({ password: "Password errata.", smtp: "Échec de l'envoi : timeout", name: "Nom ?" });
    });
});
