import { describe, expect, it } from "vitest";

import { ERROR_STRINGS } from "$lib/i18n/errors";

// Chaque code d'erreur émis par le serveur doit avoir sa traduction dans toutes les
// langues : sinon l'interface affiche le message français de repli, sans que rien
// ne le signale. Le relevé lit les sources Rust du backend.

const SOURCES = import.meta.glob<string>("../../../../backend/src/**/*.rs", { query: "?raw", import: "default", eager: true });

// Un code : "snake_case", une virgule, puis un message (phrase, format!, constante).
// Couvre CommandError::invalid("code", …), invalid("champ", "code", …),
// errors.add("champ", "code", …), FieldErrors::one(…) et les tuples ("code", "message").
const CODE = /"([a-z][a-z0-9]*(?:_[a-z0-9]+)+)",\s*(?:"[^"\n]* [^"\n]*"|&?format!\(\s*"[^"\n]* |[A-Z][A-Z_]+\b)/g;

// Fichiers dont les tuples ("clé", "Intitulé") ne sont pas des erreurs.
const NOT_ERRORS = [
    "core/smart_playlist/field.rs", // champs des playlists intelligentes : clé et intitulé
];

/** Les codes émis par le serveur, avec l'endroit où chacun apparaît en premier. */
function emittedCodes(): Map<string, string> {
    const codes = new Map<string, string>();
    for (const [file, raw] of Object.entries(SOURCES)) {
        const where = file.replace(/^.*backend\/src\//, "");
        if (NOT_ERRORS.includes(where)) continue;
        // Les modules de test peuvent fabriquer des codes : seul le code livré compte.
        const source = raw.split("#[cfg(test)]")[0];
        for (const match of source.matchAll(CODE)) {
            if (!codes.has(match[1])) codes.set(match[1], `${where}:${source.slice(0, match.index).split("\n").length}`);
        }
    }
    return codes;
}

describe("codes d'erreur du serveur", () => {
    const codes = emittedCodes();

    it("le relevé trouve les codes du serveur", () => {
        // Garde-fou : un relevé vide ferait passer le test suivant sans rien vérifier.
        expect(codes.size).toBeGreaterThan(80);
        expect(codes.has("username_taken")).toBe(true);
    });

    it.each(Object.keys(ERROR_STRINGS))("chaque code émis est traduit (%s)", (lang) => {
        const known = ERROR_STRINGS[lang].errors;
        const missing = [...codes].filter(([code]) => !(code in known)).map(([code, where]) => `${code} (${where})`);
        expect(missing).toEqual([]);
    });

    it.each(Object.keys(ERROR_STRINGS).filter((l) => l !== "fr"))("mêmes clés qu'en français (%s)", (lang) => {
        expect(Object.keys(ERROR_STRINGS[lang].errors).sort()).toEqual(Object.keys(ERROR_STRINGS.fr.errors).sort());
    });
});
