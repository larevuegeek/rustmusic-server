import { writable } from "svelte/store";

// Écran plein « Qui écoute ? » de la 0.4 (choisir, créer, modifier, supprimer un profil).
const profilPopinWriter = writable<boolean>(false);

export const profilPopinStore = {
    subscribe: profilPopinWriter.subscribe,
    open: () => profilPopinWriter.set(true),
    close: () => profilPopinWriter.set(false),
};
