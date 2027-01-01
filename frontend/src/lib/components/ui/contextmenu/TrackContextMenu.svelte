<script lang="ts">
  // Menu contextuel d'un morceau (clic droit), repris de la 0.4 : lire, file,
  // favori, playlist, tags, et une suppression au libellé choisi par l'appelant
  // (« Retirer de l'historique » sur l'accueil). `showNavigation` ajoute les liens
  // vers la fiche, l'album et l'artiste (vues de bibliothèque, comme la 0.4) ; un
  // administrateur peut aussi jouer le morceau sur les sorties du serveur.
  import Icon from "@iconify/svelte";
  import ContextMenuShell from "#lib/components/ui/contextmenu/ContextMenuShell.svelte";
  import { page } from "$app/state";
  import { goto, refreshAll } from "$app/navigation";
  import { t } from "#lib/i18n/i18n.ts";
  import { playTrackMix } from "#lib/actions/mix/RelatedMixAction.ts";
  import { addToPlaylist } from "#lib/actions/playlist/PlaylistAction.ts";
  import { sendOrToast } from "#lib/api/notify.ts";
  import { player } from "#lib/stores/player/player.store.ts";
  import { liked } from "#lib/stores/playlist/like.store.ts";
  import { popinStore } from "#lib/stores/ui/popin/popin.store.ts";
  import { toasts } from "#lib/stores/ui/popin/toast/toast.store.ts";
  import PlaylistForm from "#lib/components/playlist/PlaylistForm.svelte";
  import TagEditor from "#lib/components/tags/TagEditor.svelte";
  import { isCueTrack } from "#lib/utils/trackPath.ts";
  import type { TrackListRow } from "#lib/types/response/library.ts";
  import type { Playlist } from "#lib/types/response/playlist.ts";

  let {
    track: cible,
    x,
    y,
    onclose,
    showDelete = false,
    deleteLabel,
    ondelete,
    libraryId = null,
    showNavigation = false,
  }: {
    track: TrackListRow;
    x: number;
    y: number;
    onclose: () => void;
    showDelete?: boolean;
    deleteLabel?: string;
    ondelete?: () => void;
    /** Bibliothèque du morceau : requise pour les liens de navigation. */
    libraryId?: number | null;
    showNavigation?: boolean;
  } = $props();

  // Figé à l'ouverture : en fermant le menu, l'appelant peut vider l'état d'où il vient.
  // svelte-ignore state_referenced_locally
  const track = cible;

  let showPlaylistSub = $state(false);
  const isLiked = $derived($liked.paths.has(track.path));

  // Réécrire les fichiers du serveur est réservé aux administrateurs (règle du serveur)
  const canEditTags = $derived(page.data.me?.user.role === "admin");

  // Une intelligente se remplit seule : seules les classiques reçoivent un morceau
  const playlists = $derived(((page.data.playlists ?? []) as Playlist[]).filter((p) => !p.is_smart));

  function handlePlay() {
    player.playList([track], 0);
    onclose();
  }

  function handleAddNext() {
    player.playNext([track]);
    toasts.push({ type: "success", title: $t("notify.added_next"), message: $t("notify.track_next") });
    onclose();
  }

  function handleAddToQueue() {
    player.enqueue([track]);
    toasts.push({ type: "success", title: $t("notify.queued"), message: $t("notify.track_queued") });
    onclose();
  }

  function handleMix() {
    const library = libraryId;
    onclose();
    void playTrackMix(track, library);
  }

  function handleToggleLike() {
    liked.toggle(track.path);
    onclose();
  }

  /** Crée une playlist puis y verse le morceau. */
  function handleCreatePlaylist() {
    onclose();
    popinStore.open($t("playlist.new"), PlaylistForm, { oncreated: (pl: Playlist) => handleAddToPlaylist(pl) }, { icon: "lucide:list-music" });
  }

  async function handleAddToPlaylist(pl: Playlist) {
    onclose();
    await addToPlaylist(pl, [track]);
  }

  function handleEditTags() {
    onclose();
    popinStore.open($t("tags.edit"), TagEditor, {
      paths: [track.path],
      onsaved: () => {
        toasts.push({ type: "success", title: $t("tags.saved"), message: "" });
        void refreshAll();
      },
    }, { size: "xl", icon: "lucide:tags" });
  }

  function handleNavigate(href: string) {
    onclose();
    goto(href);
  }

  /** La carte son du serveur : tout de suite, ou à la suite de sa file ; ou l'appareil réseau choisi. */
  async function handleOutput(url: string) {
    onclose();
    await sendOrToast(url, "POST", { track_ids: [track.id] });
  }

  function handleDelete() {
    ondelete?.();
    onclose();
  }

  const item = "w-full flex items-center gap-2.5 px-3.5 py-2 text-sm text-left cursor-pointer text-(--rg-tx) hover:bg-(--rg-s2) dark:hover:bg-[#252b28] transition-colors";
  const separateur = "h-px mx-2 my-1 bg-(--rg-bd) dark:bg-white/8";
</script>

<ContextMenuShell {x} {y} largeur={220} placement="clamp" defilant class="w-55" {onclose}>
  <button class="w-full flex items-center gap-2.5 px-3.5 py-2 text-sm text-left cursor-pointer
                 text-(--rg-tx) hover:bg-green-500/15 hover:text-(--rg-gtx) transition-colors"
          onclick={handlePlay}>
    <Icon icon="lucide:play" width="14" class="opacity-60" />
    {$t("actions.play_now")}
  </button>

  <button class={item} onclick={handleAddNext}>
    <Icon icon="lucide:list-start" width="14" class="opacity-60" />
    {$t("track_view.play_next")}
  </button>

  <button class={item} onclick={handleAddToQueue}>
    <Icon icon="lucide:list-end" width="14" class="opacity-60" />
    {$t("albums_view.enqueue")}
  </button>

  <button class={item} onclick={handleMix}>
    <Icon icon="lucide:wand-sparkles" width="14" class="opacity-60" />
    {$t("mix_view.start")}
  </button>

  <div class={separateur}></div>

  <button class="favori w-full flex items-center gap-2.5 px-3.5 py-2 text-sm text-left cursor-pointer transition-colors
                 {isLiked
                   ? 'text-pink-600 dark:text-pink-400 hover:bg-pink-500/15'
                   : 'text-(--rg-tx) hover:bg-pink-500/15 hover:text-pink-600 dark:hover:text-pink-400'}"
          onclick={handleToggleLike}>
    <Icon icon={isLiked ? "lucide:heart-off" : "lucide:heart"} width="14" class={isLiked ? "" : "opacity-60"} />
    {$t(isLiked ? "actions.like_remove" : "actions.like_add")}
  </button>

  <button class="{item} justify-between" onclick={() => (showPlaylistSub = !showPlaylistSub)}>
    <span class="flex items-center gap-2.5">
      <Icon icon="lucide:list-plus" width="14" class="opacity-60" />
      {$t("menu.add_to_playlist")}
    </span>
    <Icon icon={showPlaylistSub ? "lucide:chevron-down" : "lucide:chevron-right"} width="12" class="opacity-40" />
  </button>

  {#if showPlaylistSub}
    <div class="border-t border-(--rg-bd) dark:border-white/6 bg-(--rg-hover)">
      <button type="button"
              class="w-full flex items-center gap-2.5 pl-6 pr-3 py-2 text-left text-[13px] cursor-pointer
                     text-(--rg-tx2) hover:bg-(--rg-s2) dark:hover:bg-[#252b28]"
              onclick={handleCreatePlaylist}>
        <Icon icon="lucide:plus" width="13" class="opacity-60" />
        <span class="flex-1 truncate">{$t("playlist.new")}</span>
      </button>

      {#each playlists as pl (pl.id)}
        <div class="h-px mx-2 bg-(--rg-bd) dark:bg-white/8"></div>
        <button class="w-full flex items-center gap-2.5 px-3 py-2 text-[12px] text-left cursor-pointer
                       text-(--rg-tx2) hover:bg-(--rg-s2) dark:hover:bg-[#252b28] transition-colors"
                onclick={() => handleAddToPlaylist(pl)}>
          <Icon icon={pl.icon || "lucide:list-music"} width="13" style="color: {pl.color || '#22c55e'};" class="opacity-70" />
          <span class="truncate">{pl.name}</span>
          <span class="ml-auto text-[10px] text-(--rg-mu2)">{pl.track_count}</span>
        </button>
      {/each}
    </div>
  {/if}

  {#if showNavigation && libraryId}
    <div class={separateur}></div>
    <button class={item} onclick={() => handleNavigate(`/library/${libraryId}/tracks/${track.id}`)}>
      <Icon icon="lucide:music-4" width="14" class="opacity-60" />
      {$t("actions.view_track")}
    </button>
    {#if track.album_id}
      <button class={item} onclick={() => handleNavigate(`/library/${libraryId}/albums/${track.album_id}`)}>
        <Icon icon="lucide:disc-album" width="14" class="opacity-60" />
        {$t("actions.view_album")}
      </button>
    {/if}
    {#if track.library_artist_id}
      <button class={item} onclick={() => handleNavigate(`/library/${libraryId}/artists/${track.library_artist_id}`)}>
        <Icon icon="lucide:mic-2" width="14" class="opacity-60" />
        {$t("actions.view_artist")}
      </button>
    {/if}
  {/if}

  {#if canEditTags && showNavigation}
    <div class={separateur}></div>
    <button class={item} onclick={() => handleOutput("/api/local/play")}>
      <Icon icon="lucide:speaker" width="14" class="opacity-60" />
      {$t("server.play_on_server")}
    </button>
    <button class={item} onclick={() => handleOutput("/api/local/enqueue")}>
      <Icon icon="lucide:list-plus" width="14" class="opacity-60" />
      {$t("server.server_queue")}
    </button>
    <button class={item} onclick={() => handleOutput("/api/network/play")}>
      <Icon icon="lucide:cast" width="14" class="opacity-60" />
      {$t("server.play_on_network")}
    </button>
  {/if}

  {#if canEditTags}
    <div class={separateur}></div>
    <button class="{item} disabled:opacity-50 disabled:cursor-default" disabled={isCueTrack(track.path)}
            title={isCueTrack(track.path) ? $t("msg.tags_piste_cue") : undefined} onclick={handleEditTags}>
      <Icon icon="lucide:tag" width="14" class="opacity-60" />
      {$t("tags.edit")}
    </button>
  {/if}

  {#if showDelete}
    <div class={separateur}></div>
    <button class="w-full flex items-center gap-2.5 px-3.5 py-2 text-sm text-left cursor-pointer
                   text-red-600 dark:text-red-400 hover:bg-red-500/15 hover:text-red-700 dark:hover:text-red-300 transition-colors"
            onclick={handleDelete}>
      <Icon icon="lucide:trash-2" width="14" class="opacity-60" />
      {deleteLabel ?? $t("actions.delete")}
    </button>
  {/if}
</ContextMenuShell>
