// Aperçu d'une émission de l'annuaire (clic droit / « … » d'une carte) : la
// fenêtre survit au menu qui l'a ouverte, d'où ce store plutôt qu'un état local.

import { writable } from "svelte/store";

import type { DirectoryPodcast } from "$lib/types/response/online";

export const podcastPreview = writable<DirectoryPodcast | null>(null);
