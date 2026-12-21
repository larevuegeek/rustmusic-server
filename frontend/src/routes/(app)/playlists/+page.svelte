<script lang="ts">
  // Toutes les playlists du profil (0.4) : la barre latérale n'en montre que les épinglées.
  import Icon from "@iconify/svelte";
  import { onMount } from "svelte";
  import { get } from "svelte/store";
  import { page } from "$app/state";
  import { t, tc, lang } from "$lib/i18n/i18n";
  import { formatNumber } from "$lib/utils/format";
  import { sendJson } from "$lib/api/json";
  import { importM3u, playlistTracks, setPinned } from "$lib/actions/playlist/PlaylistAction";
  import { handleTracksPlay } from "$lib/actions/library/PlayAction";
  import { couverturesPlaylists } from "$lib/stores/playlist/covers.store";
  import { liked } from "$lib/stores/playlist/like.store";
  import { recent } from "$lib/stores/recent/recent.store";
  import { settingsStore } from "$lib/stores/settings/settings.store";
  import { popinStore } from "$lib/stores/ui/popin/popin.store";
  import { selectionStore } from "$lib/stores/library/selection.store";
  import { viewMode } from "$lib/stores/library/viewMode.store";
  import { readLocal, writeLocal } from "$lib/utils/storage";
  import { sortKey, comparerNaturel } from "$lib/utils/sortKey";
  import { groupKey, toggleGroupSelection, toggleTracksGroup } from "$lib/utils/selectionGroups";
  import SearchField from "$lib/components/ui/input/SearchField.svelte";
  import SegmentedControl from "$lib/components/ui/input/SegmentedControl.svelte";
  import MenuSelect from "$lib/components/ui/menu/MenuSelect.svelte";
  import ViewModeSwitch from "$lib/components/ui/input/ViewModeSwitch.svelte";
  import EmptyResult from "$lib/components/ui/feedback/EmptyResult.svelte";
  import SelectionToggle from "$lib/components/ui/selection/SelectionToggle.svelte";
  import PlaylistCard from "$lib/components/playlist/PlaylistCard.svelte";
  import PlaylistContextMenu from "$lib/components/ui/contextmenu/PlaylistContextMenu.svelte";
  import AddPlaylistPopin from "$lib/components/playlist/popin/AddPlaylistPopin.svelte";
  import SmartPlaylistPopin from "$lib/components/playlist/smart/SmartPlaylistPopin.svelte";
  import type { TrackListRow } from "$lib/types/response/library";
  import type { Playlist } from "$lib/types/response/playlist";

  // Les mix vivent sur leur page : ce ne sont pas des playlists.
  const playlists = $derived(((page.data.playlists ?? []) as Playlist[]).filter((p) => !p.is_mix));

  // Mosaïques, titres aimés et historique : déjà chargés par la barre latérale, relus ici au besoin.
  onMount(() => {
    void couverturesPlaylists.refresh();
    void recent.refresh();
  });

  // ─── Filtres et tri (le tri est retenu d'une visite à l'autre) ───
  let recherche = $state("");
  type Sorte = "toutes" | "classiques" | "auto";
  let sorte = $state<Sorte>("toutes");
  type Tri = "recent" | "name" | "size" | "sidebar";
  const CLE_TRI = "playlists:tri";
  const triLu = readLocal(CLE_TRI, "recent");
  let tri = $state<Tri>(["recent", "name", "size", "sidebar"].includes(triLu) ? (triLu as Tri) : "recent");
  $effect(() => writeLocal(CLE_TRI, tri));

  const byName = (x: Playlist, y: Playlist) => comparerNaturel.compare(sortKey(x.name), sortKey(y.name));
  const TRI_FN: Record<Tri, (x: Playlist, y: Playlist) => number> = {
    recent: (x, y) => (y.created_at ?? "").localeCompare(x.created_at ?? "") || y.id - x.id || byName(x, y),
    name: byName,
    size: (x, y) => y.track_count - x.track_count || byName(x, y),
    sidebar: (x, y) => x.position - y.position || y.id - x.id,
  };

  const filtresActifs = $derived(!!recherche.trim() || sorte !== "toutes");
  const visibles = $derived.by(() => {
    const q = recherche.trim().toLowerCase();
    return playlists
      .filter((p) => (!q || `${p.name} ${p.description ?? ""}`.toLowerCase().includes(q)) && (sorte === "toutes" || (sorte === "auto") === p.is_smart))
      .sort(TRI_FN[tri]);
  });
  // Les raccourcis bâtis dans l'application, en tête quand rien n'est filtré.
  const montrerLikes = $derived($settingsStore.show_favorites !== "false");
  const raccourcis = $derived(!filtresActifs);

  const epinglees = $derived(playlists.filter((p) => p.pinned).length);
  const trackCount = (n: number) => ($tc(n, "home.track_one", "home.tracks_n", { n: formatNumber(n) }));
  function subtitle(p: Playlist) {
    const genre = p.is_smart ? $t("sidebar.playlist_auto") : $t("sidebar.playlist");
    // Une playlist auto pas encore évaluée compte 0 : ne pas la dire vide.
    if (p.track_count === 0) return p.is_smart ? genre : `${genre} · ${$t("sidebar.empty")}`;
    return `${genre} · ${trackCount(p.track_count)}`;
  }

  const grille = $derived($viewMode !== "list");
  let menu = $state<{ x: number; y: number; playlist: Playlist } | null>(null);

  function createPlaylist() {
    popinStore.open($t("playlist.new"), AddPlaylistPopin, {}, { icon: "material-symbols:queue-music-rounded" });
  }
  function createSmartPlaylist() {
    popinStore.open($t("playlist.new_smart"), SmartPlaylistPopin, {}, { size: "xl", icon: "lucide:sparkles", flush: true });
  }

  // Listes .m3u / .m3u8 / .xspf d'un autre lecteur : envoyées au serveur, une playlist chacune.
  let fichiers = $state<HTMLInputElement | null>(null);
  let importing = $state(false);
  async function onFiles(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const choisis = [...(input.files ?? [])];
    input.value = "";
    if (!choisis.length) return;
    importing = true;
    await importM3u(choisis);
    importing = false;
  }

  // ─── Sélection : une playlist cochée apporte tous ses titres ───
  const LIKED_KEY = "liked";
  const RECENT_KEY = "recent";
  const playlistKey = (id: number) => groupKey("playlist", 0, String(id));
  const selectLiked = () => toggleTracksGroup(LIKED_KEY, async () => (await sendJson<TrackListRow[]>("/api/playlists/liked/tracks")).result?.data ?? []);
  const selectRecent = () =>
    toggleTracksGroup(RECENT_KEY, async () => {
      const paths = get(recent).map((r) => r.path);
      if (!paths.length) return [];
      return (await sendJson<TrackListRow[]>("/api/playback/tracks", "POST", { paths })).result?.data ?? [];
    });
</script>

<div class="biblio-maquette flex flex-col h-full">
  <!-- ─── En-tête ─── -->
  <div class="shrink-0 flex flex-wrap items-center gap-x-5 gap-y-4 px-4 md:pl-8 md:pr-14 pt-6 pb-4">
    <div class="w-16 h-16 shrink-0 rounded-2xl border flex items-center justify-center text-(--rg-g)
                bg-(--rg-gbg) border-(--rg-gbd) dark:bg-linear-145 dark:from-[#15402a] dark:to-[#0e2519] max-sm:w-12 max-sm:h-12">
      <Icon icon="material-symbols:queue-music-rounded" width="30" />
    </div>
    <div class="flex-[1_1_240px] min-w-60 max-sm:min-w-0">
      <p class="text-xs font-bold uppercase tracking-widest text-(--rg-mu)">{$t("playlists_view.kicker")}</p>
      <h1 class="mt-0.5 mb-1.5 text-[34px] max-sm:text-2xl font-extrabold tracking-[-0.02em] leading-tight text-(--rg-tx)">{$t("nav.playlists")}</h1>
      <div class="flex flex-wrap items-baseline gap-x-4.5 gap-y-1.5 text-sm text-(--rg-mu)">
        <span><b class="font-bold text-(--rg-tx)">{formatNumber(playlists.length)}</b> {$tc(playlists.length, "playlists_view.count_one", "playlists_view.count_n")}</span>
        <span><b class="font-bold text-(--rg-tx)">{formatNumber(epinglees)}</b> {$tc(epinglees, "playlists_view.pinned_one", "playlists_view.pinned_n")}</span>
      </div>
    </div>
    <div class="flex flex-wrap items-center gap-2.5">
      <input bind:this={fichiers} type="file" accept=".m3u,.m3u8,.xspf,audio/x-mpegurl,application/vnd.apple.mpegurl,application/xspf+xml" multiple class="hidden" onchange={onFiles} />
      <button type="button" onclick={() => fichiers?.click()} disabled={importing} title={$t("playlists_view.import_m3u_hint")}
              class="h-10 px-4 inline-flex items-center gap-2 rounded-xl border cursor-pointer text-sm font-semibold transition-colors disabled:opacity-60
                     border-(--rg-bd2) text-(--rg-tx) hover:border-(--rg-gbd) hover:text-(--rg-gtx)">
        <Icon icon={importing ? "material-symbols:progress-activity" : "material-symbols:upload-file-outline-rounded"} width="18" class={importing ? "animate-spin" : ""} />{$t("playlists_view.import_m3u_short")}
      </button>
      <button type="button" onclick={createSmartPlaylist}
              class="h-10 px-4 inline-flex items-center gap-2 rounded-xl border cursor-pointer text-sm font-semibold transition-colors
                     border-(--rg-bd2) text-(--rg-tx) hover:border-(--rg-gbd) hover:text-(--rg-gtx)">
        <Icon icon="material-symbols:auto-awesome-outline-rounded" width="18" />{$t("playlists_view.new_smart")}
      </button>
      <button type="button" onclick={createPlaylist}
              class="h-10 px-4 inline-flex items-center gap-2 rounded-xl cursor-pointer text-sm font-bold bg-(--rg-g) text-(--rg-on-g) hover:brightness-110 transition">
        <Icon icon="material-symbols:add-rounded" width="20" />{$t("playlist.new")}
      </button>
    </div>
  </div>

  <!-- ─── Outils ─── -->
  <div class="@container shrink-0 pl-4 md:pl-8 pr-4 md:pr-14 py-3 border-t border-(--rg-line)">
    <div class="flex flex-wrap items-center gap-2.5">
      <SearchField bind:value={recherche} class="w-65 @max-4xl:flex-1 min-w-36"
                   placeholder={$t("playlists_view.filter").replace("{n}", formatNumber(playlists.length))} clearLabel={$t("genres_view.clear_filters")} />
      <SegmentedControl variant="discret" label={$t("playlists_view.kind")} value={sorte} onchange={(v) => (sorte = v as Sorte)}
                        options={[
                          { value: "toutes", label: $t("playlists_view.kind_all") },
                          { value: "classiques", label: $t("playlists_view.kind_classic") },
                          { value: "auto", label: $t("playlists_view.kind_smart") },
                        ]} />
      <span class="flex-1"></span>
      <MenuSelect value={tri} onchange={(v) => (tri = v as Tri)} labelClass="@max-xl:hidden" menuClass="w-60"
                  options={[
                    { value: "recent", label: $t("playlists_view.sort_recent"), icon: "material-symbols:schedule-outline-rounded" },
                    { value: "name", label: $t("playlists_view.sort_name"), icon: "material-symbols:sort-by-alpha-rounded" },
                    { value: "size", label: $t("playlists_view.sort_size"), icon: "material-symbols:format-list-numbered-rounded" },
                    { value: "sidebar", label: $t("playlists_view.sort_sidebar"), icon: "material-symbols:side-navigation-rounded" },
                  ]} />
      <ViewModeSwitch />
      <SelectionToggle />
    </div>
  </div>

  <!-- ─── Les playlists ─── -->
  <div class="flex-1 min-h-0 overflow-y-auto scrollbar-app pl-4 md:pl-8 pr-4 md:pr-14 pt-2 pb-16">
    {#if visibles.length === 0 && filtresActifs}
      <EmptyResult message={$t("playlists_view.no_match")} effacerLabel={$t("genres_view.clear_filters")} oneffacer={() => { recherche = ""; sorte = "toutes"; }} />
    {:else}
      <div class={grille ? "grid grid-cols-[repeat(auto-fill,minmax(176px,1fr))] max-sm:grid-cols-2 gap-x-5 gap-y-6 pt-2" : "flex flex-col"}>
        {#if raccourcis}
          {#if montrerLikes}
            <PlaylistCard liste={!grille} href="/playlist/liked" nom={$t("playlist_page.liked_title")}
                          sousTitre={`${$t("sidebar.playlist")} · ${trackCount($liked.count)}`}
                          couleur="#f43f5e" icone="material-symbols:favorite-rounded" couvertures={$couverturesPlaylists.liked ?? []}
                          selected={$selectionStore.groupes.has(LIKED_KEY)} onselect={selectLiked} />
          {/if}
          <PlaylistCard liste={!grille} href="/playlist/recent" nom={$t("playlist_page.recent_title")}
                        sousTitre={`${$t("sidebar.history")} · ${trackCount($recent.length)}`}
                        couleur="#0ea5e9" icone="material-symbols:history-rounded" couvertures={$couverturesPlaylists.recent ?? []}
                        selected={$selectionStore.groupes.has(RECENT_KEY)} onselect={selectRecent} />
        {/if}
        {#each visibles as p (p.id)}
          <PlaylistCard liste={!grille} href={`/playlist/${p.id}`} nom={p.name} sousTitre={subtitle(p)}
                        couleur={p.color} icone={p.icon} auto={p.is_smart} couvertures={$couverturesPlaylists[`playlist:${p.id}`] ?? []}
                        epinglee={p.pinned} onepingler={() => setPinned(p.id, !p.pinned)}
                        onlire={async () => handleTracksPlay(await playlistTracks(p.id))}
                        onmenu={(x, y) => (menu = { x, y, playlist: p })}
                        selected={$selectionStore.groupes.has(playlistKey(p.id))} onselect={() => toggleGroupSelection("playlist", 0, String(p.id))} />
        {/each}
      </div>
      {#if playlists.length === 0}
        <p class="mt-8 max-w-md text-sm leading-relaxed text-(--rg-mu)">{$t("playlists_view.empty_desc")}</p>
      {/if}
    {/if}
  </div>
</div>

{#if menu}
  <PlaylistContextMenu playlist={menu.playlist} x={menu.x} y={menu.y} onclose={() => (menu = null)} />
{/if}
