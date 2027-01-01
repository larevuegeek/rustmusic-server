<script lang="ts">
  // Menu d'une collection (album, genre, compositeur, playlist, dossier), repris de la 0.4 :
  // lire, à la suite, en file, playlist, atelier de tags ; pour un album, épingle et
  // pochette (Deezer, recherche, fichier envoyé). Le serveur ajoute, pour un
  // administrateur, la lecture sur sa carte son ou sur un appareil du réseau.
  import Icon from "@iconify/svelte";
  import ContextMenuShell from "#lib/components/ui/contextmenu/ContextMenuShell.svelte";
  import { page } from "$app/state";
  import { refreshAll } from "$app/navigation";
  import { t, tc, lang } from "#lib/i18n/i18n.ts";
  import { sendJson } from "#lib/api/json.ts";
  import { playAlbumMix } from "#lib/actions/mix/RelatedMixAction.ts";
  import { addToPlaylist } from "#lib/actions/playlist/PlaylistAction.ts";
  import { sendOrToast } from "#lib/api/notify.ts";
  import { player } from "#lib/stores/player/player.store.ts";
  import { pinsStore, isPinned } from "#lib/stores/library/pins.store.ts";
  import { toasts } from "#lib/stores/ui/popin/toast/toast.store.ts";
  import { shuffled } from "#lib/actions/library/PlayAction.ts";
  import DeezerCoverSearchPopin from "#lib/components/library/common/popin/DeezerCoverSearchPopin.svelte";
  import AlbumSplitPopin from "#lib/components/library/album/split/AlbumSplitPopin.svelte";
  import { reuniteAlbum } from "#lib/actions/library/AlbumSplitAction.ts";
  import type { AlbumSplitInfo, TrackListRow } from "#lib/types/response/library.ts";
  import type { Playlist } from "#lib/types/response/playlist.ts";

  type Props = {
    title: string;
    type: "album" | "playlist" | "genre" | "composer" | "folder";
    loadTracks: () => Promise<TrackListRow[]>;
    x: number;
    y: number;
    onclose: () => void;
    oncover?: () => void;
    albumId?: string | null;
    artistName?: string | null;
    /** Requis pour épingler l'album dans la barre latérale. */
    libraryId?: number | null;
    /** Ouvre l'atelier de tags sur cette collection (fourni par l'appelant). */
    onedittags?: () => void;
    /** Ajoute « Lecture aléatoire » (compositeur). */
    onshuffle?: () => void;
  };

  let { title, type, loadTracks, x, y, onclose, oncover, albumId = null, artistName = null, libraryId = null, onedittags, onshuffle }: Props = $props();

  // Réécrire les fichiers et piloter les sorties du serveur : administrateurs seulement
  const isAdmin = $derived(page.data.me?.user.role === "admin");
  const playlists = $derived(((page.data.playlists ?? []) as Playlist[]).filter((p) => !p.is_smart));
  const epingle = $derived(isPinned($pinsStore, "album", albumId));

  let loading = $state(false);
  let showPlaylistSub = $state(false);
  let showCoverSub = $state(false);
  let showDeezerSearch = $state(false);
  let showSplit = $state(false);
  // « Réunir les albums » : seulement pour un album issu d'une séparation.
  let siblings = $state(0);
  $effect(() => {
    if (type !== "album" || !albumId || libraryId == null) return;
    sendJson<AlbumSplitInfo>(`/api/libraries/${libraryId}/albums/${albumId}/split`).then(({ result }) => (siblings = result?.data?.siblings ?? 0));
  });
  let fichier = $state<HTMLInputElement | null>(null);

  const playAllKey = $derived(
    type === "album" ? "menu.play_all_album" : type === "genre" ? "menu.play_all_genre" : type === "composer" ? "menu.play_all_composer" : type === "folder" ? "folders_view.play_folder" : "menu.play_all_playlist",
  );

  /** « 1 morceau » / « n morceaux », nombre au format de la langue. */
  function count(n: number, one: string, many: string, extra: Record<string, string> = {}): string {
    return $tc(n, one, many, { n: n.toLocaleString($lang), ...extra });
  }

  /** Charge la collection, agit, ferme ; une erreur réseau ne laisse pas le menu bloqué. */
  async function withTracks(action: (tracks: TrackListRow[]) => void | Promise<void>) {
    loading = true;
    try {
      const tracks = await loadTracks();
      if (tracks.length) await action(tracks);
    } finally {
      loading = false;
      onclose();
    }
  }

  const handlePlayAll = () => withTracks((tracks) => player.playList(tracks, 0, libraryId));
  const handleShuffle = () => {
    if (onshuffle) {
      onshuffle();
      onclose();
      return;
    }
    return withTracks((tracks) => player.playList(shuffled(tracks), 0, libraryId));
  };
  const handleAddAllNext = () => withTracks((tracks) => {
    player.playNext(tracks);
    toasts.push({ type: "success", title: $t("notify.added_next"), message: count(tracks.length, "notify.next_one", "notify.next_n") });
  });
  const handleAddAllToQueue = () => withTracks((tracks) => {
    player.enqueue(tracks);
    toasts.push({ type: "success", title: $t("notify.queued"), message: count(tracks.length, "notify.queued_one", "notify.queued_n") });
  });
  function handleMix() {
    const m = { albumId, libraryId, title };
    onclose();
    if (m.albumId && m.libraryId != null) void playAlbumMix(m.libraryId, m.albumId, m.title);
  }
  const handleOnServer = () => withTracks(async (tracks) => {
    await sendOrToast("/api/local/play", "POST", { track_ids: tracks.map((tr) => tr.id) });
  });
  const handleOnNetwork = () => withTracks(async (tracks) => {
    await sendOrToast("/api/network/play", "POST", { track_ids: tracks.map((tr) => tr.id) });
  });

  const handleAddToPlaylist = (pl: Playlist) => withTracks(async (tracks) => {
    await addToPlaylist(pl, tracks);
  });

  // Lu avant `onclose()` : un appelant peut tirer ces props d'un état remis à `null`.
  async function handleTogglePin() {
    const m = { albumId, libraryId, title, epingle };
    onclose();
    if (!m.albumId || m.libraryId == null) return;
    const ok = await pinsStore.setPinned("album", m.libraryId, m.albumId, !m.epingle);
    toasts.push(ok
      ? { type: "success", title: m.title, message: $t(m.epingle ? "sidebar.unpinned" : "sidebar.pinned") }
      : { type: "error", title: $t("notify.error"), message: $t("msg.action_non_autorisee") });
  }

  function handleReunite() {
    const m = { albumId, libraryId, title };
    onclose();
    if (m.albumId && m.libraryId != null) void reuniteAlbum(m.libraryId, m.albumId, m.title);
  }

  async function handleFetchCover() {
    if (!albumId) return;
    loading = true;
    const { result } = await sendJson<string | null>(`/api/covers/albums/${albumId}/fetch`, "POST", { album_title: title, artist_name: artistName });
    loading = false;
    if (result?.data) {
      await refreshAll();
      oncover?.();
      toasts.push({ type: "success", title: $t("tags.cover"), message: $t("notify.cover_fetched") });
    } else {
      toasts.push({ type: "error", title: $t("tags.cover"), message: $t("notify.cover_not_found") });
    }
    onclose();
  }

  /** La boîte de fichier native de la 0.4 devient un envoi au serveur (JPEG, PNG, WebP, 20 Mo au plus). */
  async function handleUploadCover(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file || !albumId) return;
    loading = true;
    const body = new FormData();
    body.append("cover", file);
    const { result, error } = await sendJson<unknown>(`/api/covers/albums/${albumId}/upload`, "POST", body);
    loading = false;
    if (result?.valid) {
      await refreshAll();
      oncover?.();
      toasts.push({ type: "success", title: $t("tags.cover"), message: $t("notify.cover_updated") });
    } else {
      toasts.push({ type: "error", title: $t("notify.error"), message: error ?? $t("msg.image_refusee_jpeg_png_webp_20_mo_au_plu") });
    }
    onclose();
  }

  const item = "w-full flex items-center gap-2.5 px-3.5 py-2 text-sm text-left cursor-pointer text-(--rg-tx) hover:bg-(--rg-s2) dark:hover:bg-[#252b28] transition-colors disabled:opacity-50";
  const sousItem = "w-full flex items-center gap-2.5 pl-6 pr-3 py-2 text-[12px] text-left cursor-pointer text-(--rg-tx2) hover:bg-(--rg-s2) dark:hover:bg-[#252b28] transition-colors disabled:opacity-50";
  const separateur = "h-px mx-3 my-1 bg-(--rg-bd) dark:bg-white/8";
</script>

{#if !showDeezerSearch && !showSplit}
<ContextMenuShell {x} {y} largeur={220} placement="clamp" defilant class="w-55" {onclose}>
  <div class="px-3.5 py-1.5 mb-1">
    <p class="text-[10px] uppercase tracking-widest text-(--rg-mu) truncate">{title}</p>
  </div>

  <button class="w-full flex items-center gap-2.5 px-3.5 py-2 text-sm text-left cursor-pointer text-(--rg-tx) hover:bg-green-500/15 hover:text-(--rg-gtx) transition-colors disabled:opacity-50"
          onclick={handlePlayAll} disabled={loading}>
    <Icon icon="lucide:play" width="14" class="opacity-60" />
    {$t(playAllKey)}
  </button>

  {#if onshuffle}
    <button class={item} onclick={handleShuffle} disabled={loading}>
      <Icon icon="lucide:shuffle" width="14" class="opacity-60" />
      {$t("album_view.shuffle")}
    </button>
  {/if}

  <button class={item} onclick={handleAddAllNext} disabled={loading}>
    <Icon icon="lucide:list-start" width="14" class="opacity-60" />
    {$t("track_view.play_next")}
  </button>

  <button class={item} onclick={handleAddAllToQueue} disabled={loading}>
    <Icon icon="lucide:list-end" width="14" class="opacity-60" />
    {$t("menu.enqueue_all")}
  </button>

  {#if type === "album" && albumId && libraryId != null}
    <button class={item} onclick={handleMix} disabled={loading}>
      <Icon icon="lucide:wand-sparkles" width="14" class="opacity-60" />
      {$t("mix_view.start")}
    </button>
  {/if}

  {#if isAdmin}
    <div class={separateur}></div>
    <button class={item} onclick={handleOnServer} disabled={loading}>
      <Icon icon="lucide:speaker" width="14" class="opacity-60" />
      {$t("server.play_on_server")}
    </button>
    <button class={item} onclick={handleOnNetwork} disabled={loading}>
      <Icon icon="lucide:cast" width="14" class="opacity-60" />
      {$t("server.play_on_network")}
    </button>
  {/if}

  {#if onedittags && isAdmin}
    <div class={separateur}></div>
    <button class={item} onclick={() => { onedittags(); onclose(); }}>
      <Icon icon="lucide:table-properties" width="14" class="opacity-60" />
      {$t("workshop.fix_tags")}
    </button>
  {/if}

  {#if type === "album" && albumId && libraryId != null}
    {#if !(onedittags && isAdmin)}<div class={separateur}></div>{/if}
    <button class={item} onclick={() => (showSplit = true)}>
      <Icon icon="lucide:split" width="14" class="opacity-60" />
      {$t("album_split.menu_split")}
    </button>
    {#if siblings > 0}
      <button class={item} onclick={handleReunite}>
        <Icon icon="lucide:merge" width="14" class="opacity-60" />
        {$t("album_split.menu_reunite")}
      </button>
    {/if}
  {/if}

  <div class={separateur}></div>

  <button class="{item} justify-between" onclick={() => (showPlaylistSub = !showPlaylistSub)}>
    <span class="flex items-center gap-2.5">
      <Icon icon="lucide:list-music" width="14" class="opacity-60" />
      {$t("menu.add_to_playlist")}
    </span>
    <Icon icon={showPlaylistSub ? "lucide:chevron-down" : "lucide:chevron-right"} width="12" class="opacity-40" />
  </button>

  {#if showPlaylistSub}
    <div class="border-t border-(--rg-bd) dark:border-white/6 bg-(--rg-hover)">
      {#if playlists.length === 0}
        <div class="flex flex-col items-center py-4 px-3">
          <Icon icon="lucide:list-music" width="16" class="text-(--rg-mu2) mb-1.5" />
          <p class="text-[11px] text-(--rg-mu)">{$t("menu.no_playlist")}</p>
        </div>
      {:else}
        {#each playlists as pl, i (pl.id)}
          {#if i > 0}<div class="h-px mx-2 bg-(--rg-bd) dark:bg-white/8"></div>{/if}
          <button class={sousItem} onclick={() => handleAddToPlaylist(pl)} disabled={loading}>
            <Icon icon={pl.icon || "lucide:list-music"} width="13" style="color: {pl.color || '#22c55e'};" class="opacity-70" />
            <span class="truncate">{pl.name}</span>
            <span class="ml-auto text-[10px] text-(--rg-mu2)">{pl.track_count}</span>
          </button>
        {/each}
      {/if}
    </div>
  {/if}

  {#if type === "album" && albumId}
    <div class={separateur}></div>

    {#if libraryId != null}
      <button class={item} onclick={handleTogglePin}>
        <Icon icon={epingle ? "material-symbols:keep-off-outline-rounded" : "material-symbols:keep-outline-rounded"} width="15" class="opacity-60" />
        {$t(epingle ? "sidebar.unpin" : "sidebar.pin")}
      </button>
    {/if}

    <button class="{item} justify-between" onclick={() => (showCoverSub = !showCoverSub)}>
      <span class="flex items-center gap-2.5">
        <Icon icon="lucide:image" width="14" class="opacity-60" />
        {$t("menu.change_cover")}
      </span>
      <Icon icon={showCoverSub ? "lucide:chevron-down" : "lucide:chevron-right"} width="12" class="opacity-40" />
    </button>

    {#if showCoverSub}
      <div class="border-t border-(--rg-bd) dark:border-white/6 bg-(--rg-hover)">
        <button class={sousItem} onclick={handleFetchCover} disabled={loading}>
          <Icon icon="lucide:wand-sparkles" width="13" class="opacity-60" />
          {$t("menu.cover_from_deezer")}
        </button>
        <div class="h-px mx-2 bg-(--rg-bd) dark:bg-white/8"></div>
        <button class={sousItem} onclick={() => (showDeezerSearch = true)}>
          <Icon icon="lucide:search" width="13" class="opacity-60" />
          {$t("menu.cover_search_deezer")}
        </button>
        <div class="h-px mx-2 bg-(--rg-bd) dark:bg-white/8"></div>
        <button class={sousItem} onclick={() => fichier?.click()} disabled={loading}>
          <Icon icon="lucide:folder-open" width="13" class="opacity-60" />
          {$t("menu.cover_pick_file")}
        </button>
        <input bind:this={fichier} type="file" accept="image/jpeg,image/png,image/webp" class="hidden" onchange={handleUploadCover} />
      </div>
    {/if}
  {/if}
</ContextMenuShell>
{/if}

{#if showDeezerSearch && albumId}
  <DeezerCoverSearchPopin {albumId} initialQuery={artistName ? `${artistName} ${title}` : title}
                          onclose={() => { showDeezerSearch = false; onclose(); }} {oncover} />
{/if}

{#if showSplit && albumId && libraryId != null}
  <AlbumSplitPopin {libraryId} {albumId} {title} {onclose} />
{/if}
