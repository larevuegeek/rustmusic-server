<script lang="ts">
  // Nouvelle playlist (0.4) : aperçu, nom, description, couleur et icône.
  // `apresCreation` : la création vient d'un menu (« Ajouter à une playlist ») qui y verse
  // aussitôt son morceau ; sinon on ouvre la playlist créée.
  import { goto } from "$app/navigation";
  import { t } from "$lib/i18n/i18n";
  import { sendJson } from "$lib/api/json";
  import { refreshPlaylists } from "$lib/actions/playlist/PlaylistAction";
  import { popinStore } from "$lib/stores/ui/popin/popin.store";
  import type { Playlist } from "$lib/types/response/playlist";
  import { PLAYLIST_COLORS, PLAYLIST_ICONS } from "../playlistConfig";
  import PlaylistFields from "./PlaylistFields.svelte";
  import PlaylistPopinFooter from "./PlaylistPopinFooter.svelte";

  let { apresCreation }: { apresCreation?: (pl: Playlist) => void } = $props();

  let name = $state("");
  let description = $state("");
  let colorIndex = $state(0);
  let iconIndex = $state(0);
  let isSubmitting = $state(false);
  let errorName = $state("");

  const color = $derived(PLAYLIST_COLORS[colorIndex]);
  // Bouton principal aux couleurs de la playlist.
  const submitStyle = $derived(`background: ${color}; color: #fff; box-shadow: 0 2px 12px ${color}40;`);

  async function submit() {
    errorName = "";
    if (!name.trim()) {
      errorName = $t("forms.name_required");
      return;
    }
    isSubmitting = true;
    const { result, error } = await sendJson<Playlist>("/api/playlists", "POST", {
      name: name.trim(),
      description: description.trim() || null,
      color,
      icon: PLAYLIST_ICONS[iconIndex].id,
    });
    isSubmitting = false;
    if (!result?.valid || !result.data) {
      // Le serveur dit ce qui ne va pas dans le nom ; sinon le message général
      errorName = result?.errors.name ?? error ?? $t("forms.error_generic");
      return;
    }
    popinStore.close();
    await refreshPlaylists();
    if (apresCreation) apresCreation(result.data);
    else await goto(`/playlist/${result.data.id}`);
  }
</script>

<PlaylistFields bind:name bind:description bind:colorIndex bind:iconIndex
                apercuNom={$t("playlist.new")} apercuSous="{$t('home.tracks_n').replace('{n}', '0')} · {$t('home.playlist')}"
                namePlaceholder={$t("popins.playlist_name_placeholder")} error={errorName} disabled={isSubmitting} onsubmit={submit} />

<PlaylistPopinFooter bleed cancelLabel={$t("common.cancel")} oncancel={() => popinStore.close()} cancelDisabled={isSubmitting}
                     submitLabel={isSubmitting ? $t("forms.creating") : $t("common.create")} submitIcon="material-symbols:add-rounded"
                     onsubmit={submit} busy={isSubmitting} {submitStyle} />
