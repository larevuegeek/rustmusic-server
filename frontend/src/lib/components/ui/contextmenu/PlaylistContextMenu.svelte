<script lang="ts">
  // Les actions d'une playlist, au clic droit sur sa carte (repris de la 0.4) : lire, modifier,
  // exporter en .m3u, export automatique, épingler, supprimer.
  import Icon from "@iconify/svelte";
  import ContextMenuShell from "$lib/components/ui/contextmenu/ContextMenuShell.svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { t } from "$lib/i18n/i18n";
  import { player } from "$lib/stores/player/player.store";
  import { popinStore } from "$lib/stores/ui/popin/popin.store";
  import { toasts } from "$lib/stores/ui/popin/toast/toast.store";
  import { exportM3u, playlistTracks, removePlaylist, setAutoExport, setPinned } from "$lib/actions/playlist/PlaylistAction";
  import EditPlaylistPopin from "$lib/components/playlist/popin/EditPlaylistPopin.svelte";
  import SmartPlaylistPopin from "$lib/components/playlist/smart/SmartPlaylistPopin.svelte";
  import type { Playlist } from "$lib/types/response/playlist";

  let { x, y, playlist, onclose }: {
    x: number;
    y: number;
    playlist: Playlist;
    onclose: () => void;
  } = $props();

  async function play() {
    onclose();
    const pistes = await playlistTracks(playlist.id);
    if (!pistes.length) {
      toasts.push({ type: "info", title: playlist.name, message: $t("playlist.empty") });
      return;
    }
    player.playList(pistes, 0);
  }

  function edit() {
    onclose();
    if (playlist.is_smart) {
      popinStore.open($t("playlist.new_smart"), SmartPlaylistPopin, { playlistId: playlist.id }, { size: "xl", icon: "lucide:sparkles", flush: true });
    } else {
      popinStore.open($t("menu.edit_playlist"), EditPlaylistPopin, { playlist }, { icon: "material-symbols:edit-outline-rounded" });
    }
  }

  function exporter() {
    onclose();
    void exportM3u(playlist);
  }

  // Export automatique : bascule sur place, le menu reste ouvert ; revient en arrière si l'activation échoue.
  // svelte-ignore state_referenced_locally
  let autoExport = $state(!!playlist.auto_export);
  async function toggleAutoExport() {
    const next = !autoExport;
    autoExport = next;
    if (!(await setAutoExport(playlist, next))) autoExport = !next;
  }

  async function pin() {
    onclose();
    await setPinned(playlist.id, !playlist.pinned);
  }

  // Deux temps : un premier clic prévient, le second supprime.
  let confirmRemove = $state(false);
  async function remove() {
    if (!confirmRemove) {
      confirmRemove = true;
      return;
    }
    onclose();
    // On quitte la page si c'est celle qu'on regardait : elle désignerait une playlist disparue.
    if ((await removePlaylist(playlist)) && page.url.pathname === `/playlist/${playlist.id}`) await goto("/playlists");
  }

  const ligne = "w-full flex items-center gap-2.5 px-3.5 py-2 text-sm text-left cursor-pointer transition-colors";
  const neutre = "text-(--rg-tx) hover:bg-(--rg-s2) dark:hover:bg-[#252b28]";
</script>

<ContextMenuShell {x} {y} largeur={220} class="w-55" {onclose}>
    <button role="menuitem" class="{ligne} text-(--rg-tx) hover:bg-green-500/15 hover:text-(--rg-gtx)" onclick={play}>
      <Icon icon="lucide:play" width="14" class="opacity-60" />{$t("playlist.play")}
    </button>

    <button role="menuitem" class="{ligne} {neutre}" onclick={edit}>
      <Icon icon={playlist.is_smart ? "lucide:sparkles" : "lucide:pen-line"} width="14" class="opacity-60" />
      {playlist.is_smart ? $t("playlist.edit_rules") : $t("playlist.edit")}
    </button>

    <button role="menuitem" class="{ligne} {neutre}" onclick={exporter}>
      <Icon icon="material-symbols:download-rounded" width="15" class="opacity-60" />{$t("playlist.export_m3u")}
    </button>
    {#if !playlist.is_mix}
      <button class="{ligne} {neutre}" onclick={toggleAutoExport} role="menuitemcheckbox" aria-checked={autoExport}>
        <Icon icon="material-symbols:sync-saved-locally-outline-rounded" width="15" class="opacity-60" />
        <span class="flex-1 min-w-0 truncate">{$t("playlist_export.menu")}</span>
        <span class="relative w-7.5 h-4.5 shrink-0 rounded-full transition-colors {autoExport ? 'bg-(--rg-g)' : 'bg-(--rg-off)'}" aria-hidden="true">
          <span class="absolute top-0.5 w-3.5 h-3.5 rounded-full bg-white shadow transition-[left] {autoExport ? 'left-3.5' : 'left-0.5'}"></span>
        </span>
      </button>
    {/if}

    <button role="menuitem" class="{ligne} {neutre}" onclick={pin}>
      <Icon icon={playlist.pinned ? "material-symbols:keep-off-outline-rounded" : "material-symbols:keep-outline-rounded"} width="15" class="opacity-60" />
      {playlist.pinned ? $t("sidebar.unpin") : $t("sidebar.pin")}
    </button>

    <div class="h-px mx-2 my-1 bg-(--rg-bd) dark:bg-white/8"></div>

    <button role="menuitem" class="{ligne} text-red-600 dark:text-red-400 hover:bg-red-500/10 {confirmRemove ? 'bg-red-500/10 font-semibold' : ''}" onclick={remove}>
      <Icon icon="lucide:trash-2" width="14" class="opacity-60" />
      {confirmRemove ? $t("profil.confirm_delete") : $t("playlist.delete")}
    </button>
</ContextMenuShell>
