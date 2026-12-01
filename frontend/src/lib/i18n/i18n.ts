// Langues de l'interface : français, anglais, espagnol, allemand, italien.
//
// Les dictionnaires sont ceux de RustMusic 0.5 (locales/*.json, mêmes clés),
// complétés par les libellés propres au serveur (server.ts). Une langue n'est
// chargée qu'à son premier usage ; le choix est retenu par navigateur, sinon
// la langue du navigateur, sinon le français.

import { derived, get, writable } from "svelte/store";

import { SERVER_STRINGS } from "$lib/i18n/server";
import { UI_STRINGS } from "$lib/i18n/ui";
import { MESSAGE_STRINGS } from "$lib/i18n/messages";
import { ERROR_STRINGS } from "$lib/i18n/errors";

export const LANGUAGES = [
    { code: "fr", name: "Français" },
    { code: "en", name: "English" },
    { code: "es", name: "Español" },
    { code: "de", name: "Deutsch" },
    { code: "it", name: "Italiano" },
] as const;

export type Lang = (typeof LANGUAGES)[number]["code"];
type Dictionary = Record<string, unknown>;

const KEY = "rustmusic.lang";
const loaders: Record<Lang, () => Promise<{ default: Dictionary }>> = {
    fr: () => import("$lib/i18n/locales/fr.json"),
    en: () => import("$lib/i18n/locales/en.json"),
    es: () => import("$lib/i18n/locales/es.json"),
    de: () => import("$lib/i18n/locales/de.json"),
    it: () => import("$lib/i18n/locales/it.json"),
};

function initial(): Lang {
    const known = (code: string | null | undefined): code is Lang => LANGUAGES.some((l) => l.code === code);
    try {
        const saved = localStorage.getItem(KEY);
        if (known(saved)) return saved;
    } catch {
        // stockage indisponible
    }
    const browser = typeof navigator !== "undefined" ? navigator.language.slice(0, 2) : "fr";
    return known(browser) ? browser : "fr";
}

export const lang = writable<Lang>(typeof window === "undefined" ? "fr" : initial());
const dictionaries = writable<Partial<Record<Lang, Dictionary>>>({});

/** Les dictionnaires de la langue choisie (et du français, en repli), avant le premier affichage. */
export async function ready() {
    let code: Lang = "fr";
    lang.subscribe((value) => (code = value))();
    await Promise.all([load(code), code === "fr" ? null : load("fr")]);
}

async function load(code: Lang) {
    const { default: dictionary } = await loaders[code]();
    dictionaries.update((all) => ({ ...all, [code]: dictionary }));
}

lang.subscribe((code) => {
    if (typeof document !== "undefined") document.documentElement.lang = code;
    load(code);
    if (code !== "fr") load("fr");
});

export function setLang(code: Lang) {
    try {
        localStorage.setItem(KEY, code);
    } catch {
        // le choix ne survit pas au rechargement
    }
    lang.set(code);
    // Les libellés calculés au chargement des pages suivent la nouvelle langue
    if (typeof location !== "undefined") location.reload();
}

function lookup(dictionary: Dictionary | undefined, key: string): string | null {
    let node: unknown = dictionary;
    for (const part of key.split(".")) {
        if (node === null || typeof node !== "object") return null;
        node = (node as Dictionary)[part];
    }
    return typeof node === "string" ? node : null;
}

/** `$t("player.queue")`, `$t("server.items", { count: 3 })` : la langue choisie, sinon le français. */
export const t = derived([lang, dictionaries], ([$lang, $dictionaries]) => (key: string, params: Record<string, string | number | null | undefined> = {}) => {
    const text =
        lookup(SERVER_STRINGS[$lang], key) ??
        lookup(UI_STRINGS[$lang], key) ??
        lookup(MESSAGE_STRINGS[$lang], key) ??
        lookup(ERROR_STRINGS[$lang], key) ??
        lookup(UI_STRINGS.fr, key) ??
        lookup(MESSAGE_STRINGS.fr, key) ??
        lookup(ERROR_STRINGS.fr, key) ??
        lookup($dictionaries[$lang], key) ??
        lookup(SERVER_STRINGS.fr, key) ??
        lookup($dictionaries.fr, key) ??
        key;
    return text.replace(/\{(\w+)\}/g, (match, name) => (name in params ? String(params[name] ?? "") : match));
});

/** Le texte d'un code d'erreur du serveur (`errors.<code>`) dans la langue choisie, `null` s'il est inconnu. */
export function errorText(code: unknown): string | null {
    if (typeof code !== "string" || !/^[a-z0-9_]+$/.test(code)) return null;
    const key = `errors.${code}`;
    const text = get(t)(key);
    return text === key ? null : text;
}
