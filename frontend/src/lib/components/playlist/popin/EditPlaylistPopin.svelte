<script lang="ts">
  // Modifier une playlist (0.4) : mêmes champs que la création, et sa suppression en deux temps.
  import Icon from "@iconify/svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { t } from "$lib/i18n/i18n";
  import { sendJson } from "$lib/api/json";
  import { refreshPlaylists, removePlaylist } from "$lib/actions/playlist/PlaylistAction";
  import { popinStore } from "$lib/stores/ui/popin/popin.store";
  import type { Playlist } from "$lib/types/response/playlist";
  import { PLAYLIST_COLORS, PLAYLIST_ICONS } from "../playlistConfig";
  import PlaylistFields from "./PlaylistFields.svelte";
  import PlaylistPopinFooter from "./PlaylistPopinFooter.svelte";

  let { playlist }: { playlist: Playlist } = $props();

  // Le formulaire part d'une copie : la playlist ouverte ne bouge qu'à l'enregistrement.
  // svelte-ignore state_referenced_locally
  const depart = playlist;
  let name = $state(depart.name);
  let description = $state(depart.description ?? "");
  let colorIndex = $state(Math.max(0, PLAYLIST_COLORS.indexOf(depart.color)));
  let iconIndex = $state(Math.max(0, PLAYLIST_ICONS.findIndex((i) => i.id === depart.icon)));
  let isSubmitting = $state(false);
  let errorName = $state("");
  let showDeleteConfirm = $state(false);

  const color = $derived(PLAYLIST_COLORS[colorIndex]);
  const submitStyle = $derived(`background: ${color}; color: #fff; box-shadow: 0 2px 12px ${color}40;`);
  const n = depart.track_count;

  async function submit() {
    errorName = "";
    if (!name.trim()) {
      errorName = $t("forms.name_required");
      return;
    }
    isSubmitting = true;
    const { result, error } = await sendJson<Playlist>(`/api/playlists/${depart.id}`, "PUT", {
      name: name.trim(),
      description: description.trim() || null,
      color,
      icon: PLAYLIST_ICONS[iconIndex].id,
    });
    isSubmitting = false;
    if (!result?.valid) {
      errorName = result?.errors.name ?? error ?? $t("forms.error_generic");
      return;
    }
    popinStore.close();
    await refreshPlaylists();
  }

  async function handleDelete() {
    isSubmitting = true;
    const ok = await removePlaylist(depart);
    isSubmitting = false;
    if (!ok) return;
    popinStore.close();
    // La page de la playlist supprimée ne désignerait plus rien
    if (page.url.pathname === `/playlist/${depart.id}`) await goto("/playlists");
  }
</script>

<PlaylistFields bind:name bind:description bind:colorIndex bind:iconIndex
                apercuNom={depart.name} apercuSous="{n === 1 ? $t('home.track_one') : $t('home.tracks_n').replace('{n}', String(n))} · {$t('home.playlist')}"
                namePlaceholder={$t("popins.playlist_name")} error={errorName} disabled={isSubmitting} onsubmit={submit} />

<PlaylistPopinFooter bleed cancelLabel={$t("common.cancel")} oncancel={() => popinStore.close()} cancelDisabled={isSubmitting}
                     submitLabel={isSubmitting ? $t("forms.saving") : $t("common.save")} submitIcon="material-symbols:check-rounded"
                     onsubmit={submit} busy={isSubmitting} {submitStyle}>
  {#snippet start()}
    <!-- Suppression en deux temps -->
    {#if !showDeleteConfirm}
      <button type="button" disabled={isSubmitting} onclick={() => (showDeleteConfirm = true)}
              class="flex items-center gap-1.5 text-sm font-semibold text-red-600 dark:text-red-400 hover:underline underline-offset-2 cursor-pointer disabled:opacity-50 disabled:cursor-default">
        <Icon icon="material-symbols:delete-outline-rounded" width="17" />{$t("common.delete")}
      </button>
    {:else}
      <span class="text-xs font-semibold text-red-600 dark:text-red-400 truncate">{$t("profil.confirm_delete")}</span>
      <button type="button" disabled={isSubmitting} onclick={handleDelete}
              class="shrink-0 h-8 px-3 rounded-lg text-xs font-bold text-white bg-red-600 hover:brightness-110 cursor-pointer transition disabled:opacity-50 disabled:cursor-default">
        {$t("common.confirm")}
      </button>
      <button type="button" onclick={() => (showDeleteConfirm = false)}
              class="shrink-0 h-8 px-3 rounded-lg text-xs font-semibold text-(--rg-tx2) hover:bg-(--rg-hover) hover:text-(--rg-tx) cursor-pointer transition-colors">
        {$t("common.cancel")}
      </button>
    {/if}
  {/snippet}
</PlaylistPopinFooter>
