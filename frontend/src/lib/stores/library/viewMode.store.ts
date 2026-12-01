import { writable } from "svelte/store";
import { readLocal, writeLocal } from "$lib/utils/storage";

// Grille ou liste, partagé par toutes les vues de la bibliothèque (0.4, viewMode.store).
export type ViewMode = "grid" | "list";

const viewModeWriter = writable<ViewMode>(typeof window !== "undefined" && readLocal("viewMode", "grid") === "list" ? "list" : "grid");

viewModeWriter.subscribe((value) => {
    if (typeof window !== "undefined") writeLocal("viewMode", value);
});

export const viewMode = {
    subscribe: viewModeWriter.subscribe,
    toggle: () => viewModeWriter.update((v) => (v === "grid" ? "list" : "grid")),
    set: (mode: ViewMode) => viewModeWriter.set(mode),
};
