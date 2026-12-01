import { writable } from "svelte/store";

// Jeu de travail de l'atelier de tags quand il ne vient pas d'un album (sélection,
// dossier) : une liste de chemins ne tient pas dans une URL, elle passe par ici
// (comme le tagWorkshop.store de la 0.4). La page n'est alors pas rechargeable.

export type WorkshopSet = {
    paths: string[];
    /** Ce que l'en-tête de l'atelier affiche (« Sélection », nom du dossier…). */
    label: string;
    /** Où revenir. */
    from: string | null;
};

export const tagWorkshop = writable<WorkshopSet | null>(null);
