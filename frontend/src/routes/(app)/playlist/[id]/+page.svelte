<script lang="ts">
  // Une playlist, rangée ou auto (0.4) : la page commune des playlists, avec ses actions
  // (modifier, épingler, exporter, supprimer, retirer un titre).
  import Icon from "@iconify/svelte";
  import { page } from "$app/state";
  import { goto } from "$app/navigation";
  import { t, lang } from "$lib/i18n/i18n";
  import { sendOrToast } from "$lib/api/notify";
  import { exportM3u, refreshPlaylists, removePlaylist, setPinned } from "$lib/actions/playlist/PlaylistAction";
  import { popinStore } from "$lib/stores/ui/popin/popin.store";
  import RoundButton from "$lib/components/ui/button/RoundButton.svelte";
  import PlaylistTracksView from "$lib/components/playlist/PlaylistTracksView.svelte";
  import EditPlaylistPopin from "$lib/components/playlist/popin/EditPlaylistPopin.svelte";
  import SmartPlaylistPopin from "$lib/components/playlist/smart/SmartPlaylistPopin.svelte";
  import { summarizeRules, type FieldOption } from "$lib/components/playlist/smart/types";
  import type { Library, TrackListRow } from "$lib/types/response/library";

  let { data } = $props();

  const playlist = $derived(data.playlist);
  // Ligne de playlist de chaque morceau : c'est elle qu'on retire, pas le morceau.
  const itemIds = $derived(new Map(data.items.map((x) => [x.library_track_id, x.playlist_item_id])));
  // Retirés à l'instant : la ligne disparaît sans attendre la relecture.
  let retires = $state(new Set<string>());
  const tracks = $derived(data.tracks.filter((x) => !retires.has(x.id)));

  // La bibliothèque par défaut : ses colonnes et ses liens servent au tableau.
  const libraries = $derived((page.data.libraries ?? []) as Library[]);
  const libraryId = $derived(libraries.find((l) => l.is_default)?.id ?? libraries[0]?.id ?? 0);

  // Une playlist auto affiche ses règles en clair : un nom resté d'une autre recette se voit tout de suite.
  const rules = $derived.by(() => {
    if (!data.rules) return null;
    void $t; // relu au changement de langue
    return summarizeRules(data.rules.group, data.rules.vocabulary, data.rules.vocabulary.fields as FieldOption[]);
  });
  const subtitle = $derived(rules ?? playlist.description ?? null);

  async function remove(track: TrackListRow) {
    const itemId = itemIds.get(track.id);
    if (itemId == null) return;
    retires = new Set([...retires, track.id]);
    await sendOrToast(`/api/playlists/items/${itemId}`, "DELETE");
    await refreshPlaylists();
    retires = new Set();
  }

  function edit() {
    if (playlist.is_smart) {
      popinStore.open($t("playlist.new_smart"), SmartPlaylistPopin, { playlistId: playlist.id }, { size: "xl", icon: "lucide:sparkles", flush: true });
    } else {
      popinStore.open($t("playlist_page.edit_playlist"), EditPlaylistPopin, { playlist }, { icon: "material-symbols:edit-outline-rounded" });
    }
  }

  // ─── Suppression, après confirmation ───
  let confirmDelete = $state(false);
  const confirmParts = $derived.by(() => {
    const n = tracks.length;
    return $t(n === 1 ? "playlist_page.delete_confirm_one" : "playlist_page.delete_confirm_n")
      .replace("{n}", n.toLocaleString($lang))
      .split("{name}");
  });
  async function deletePlaylist() {
    confirmDelete = false;
    if (await removePlaylist(playlist)) await goto("/playlists");
  }
</script>

<svelte:window onkeydown={(e) => { if (confirmDelete && e.key === "Escape") confirmDelete = false; }} />

<PlaylistTracksView
  title={playlist.name}
  kicker={playlist.is_mix ? $t("mix_view.custom_kind") : playlist.is_smart ? $t("playlist.new_smart") : $t("home.playlist")}
  {subtitle}
  color={playlist.color}
  icon={playlist.icon || (playlist.is_smart ? "lucide:sparkles" : "material-symbols:queue-music-rounded")}
  {tracks}
  {libraryId}
  emptyTitle={$t("playlist_page.empty_playlist")}
  emptyDesc={$t("playlist_page.empty_playlist_desc")}
  onremove={playlist.is_smart ? undefined : remove}
  removeLabel={$t("playlist_page.remove_playlist")}
>
  {#snippet actions()}
    <!-- Une playlist auto se modifie par ses règles, pas par sa liste. -->
    <RoundButton icon={playlist.is_smart ? "lucide:sparkles" : "material-symbols:edit-outline-rounded"}
                 title={playlist.is_smart ? $t("playlist_page.rules") : $t("playlist_page.modify")} onclick={edit} />
    <RoundButton icon={playlist.pinned ? "material-symbols:keep-rounded" : "material-symbols:keep-outline-rounded"}
                 title={playlist.pinned ? $t("sidebar.unpin") : $t("sidebar.pin")} pressed={playlist.pinned}
                 onclick={() => setPinned(playlist.id, !playlist.pinned)} />
    <RoundButton icon="material-symbols:download-rounded" title={$t("playlist.export_m3u")} onclick={() => exportM3u(playlist)} />
    <RoundButton icon="material-symbols:delete-outline-rounded" title={$t("playlist_page.delete_playlist")} onclick={() => (confirmDelete = true)} />
  {/snippet}
</PlaylistTracksView>

{#if confirmDelete}
  <div class="fixed inset-0 z-50 flex items-center justify-center">
    <button type="button" class="absolute inset-0 bg-black/60 backdrop-blur-sm cursor-default"
            onclick={() => (confirmDelete = false)} aria-label={$t("common.close")}></button>
    <div role="alertdialog" aria-modal="true" aria-labelledby="pl-suppr"
         class="relative w-full max-w-sm mx-4 p-6 rounded-2xl border bg-(--rg-carte) border-(--rg-bd) shadow-2xl text-center">
      <span class="mx-auto mb-4 w-12 h-12 rounded-full bg-red-500/10 flex items-center justify-center">
        <Icon icon="material-symbols:delete-outline-rounded" width="22" class="text-red-500" />
      </span>
      <h3 id="pl-suppr" class="mb-1 text-base font-bold text-(--rg-tx)">{$t("playlist_page.delete_playlist")}</h3>
      <p class="mb-6 text-sm text-(--rg-mu)">{confirmParts[0]}<strong class="text-(--rg-tx)">{playlist.name}</strong>{confirmParts[1] ?? ""}</p>
      <div class="flex gap-3">
        <button type="button" class="flex-1 h-10 rounded-xl text-sm font-semibold cursor-pointer text-(--rg-tx2) hover:bg-(--rg-hover)"
                onclick={() => (confirmDelete = false)}>{$t("common.cancel")}</button>
        <button type="button" class="flex-1 h-10 rounded-xl text-sm font-bold cursor-pointer bg-red-500 text-white hover:bg-red-600"
                onclick={deletePlaylist}>{$t("common.delete")}</button>
      </div>
    </div>
  </div>
{/if}
