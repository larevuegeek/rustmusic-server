<script lang="ts">
  // Résultats de recherche (repris de la 0.4) : meilleur résultat, morceaux, albums, artistes,
  // compositeurs ; filtrables par type. La requête vit dans l'adresse (`?q=`) : « Voir tout »
  // de la barre du haut y mène, et un lien partagé rouvre la même recherche.
  import Icon from "@iconify/svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";

  import { lang, t } from "$lib/i18n/i18n";
  import { sendJson } from "$lib/api/json";
  import TrackContextMenu from "$lib/components/ui/contextmenu/TrackContextMenu.svelte";
  import ArtistAvatar from "$lib/components/ui/image/ArtistAvatar.svelte";
  import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
  import SegmentedControl from "$lib/components/ui/input/SegmentedControl.svelte";
  import PageState from "$lib/components/ui/layout/PageState.svelte";
  import QualityBadge from "$lib/components/ui/text/QualityBadge.svelte";
  import { player } from "$lib/stores/player/player.store";
  import type { SearchResult, TrackListRow } from "$lib/types/response/library";
  import { formatCourt, minutesSeconds, trackTier } from "$lib/utils/audioFormat";

  const query = $derived(page.url.searchParams.get("q")?.trim() ?? "");
  let results = $state<SearchResult[]>([]);
  let loading = $state(false);
  // Fiches complètes des morceaux trouvés (durée, qualité, album), par chemin.
  let fiches = $state<Map<string, TrackListRow>>(new Map());
  let menu = $state<{ x: number; y: number; track: TrackListRow } | null>(null);

  type Filtre = "all" | "tracks" | "albums" | "artists" | "composers";
  let filtre = $state<Filtre>("all");

  // Nouvelle requête : on repart de « Tout » et des résultats de celle-ci seulement.
  $effect(() => {
    const q = query;
    filtre = "all";
    if (q.length >= 2) void doSearch(q);
    else {
      loading = false;
      results = [];
      fiches = new Map();
    }
  });

  async function doSearch(q: string) {
    loading = true;
    const { result } = await sendJson<SearchResult[]>(`/api/libraries/search?q=${encodeURIComponent(q)}&limit=50`);
    // Une autre recherche est partie entre-temps : celle-ci n'est plus la bonne.
    if (q !== query) return;
    results = result?.data ?? [];
    const paths = results.filter((r) => r.result_type === "track" && r.path).map((r) => r.path as string);
    const rows = paths.length ? await sendJson<TrackListRow[]>("/api/playback/tracks", "POST", { paths }) : null;
    if (q !== query) return;
    fiches = new Map((rows?.result?.data ?? []).map((row) => [row.path, row]));
    loading = false;
  }

  const tracks = $derived(results.filter((r) => r.result_type === "track"));
  const albums = $derived(results.filter((r) => r.result_type === "album"));
  const artists = $derived(results.filter((r) => r.result_type === "artist"));
  const composers = $derived(results.filter((r) => r.result_type === "composer"));
  // Le meilleur résultat : un album d'abord, sinon un morceau, un artiste, un compositeur.
  const top = $derived(albums[0] ?? tracks[0] ?? artists[0] ?? composers[0] ?? null);

  const n = (x: number) => x.toLocaleString($lang);
  const fiche = (r: SearchResult) => (r.path ? fiches.get(r.path) : undefined);

  /** Les morceaux trouvés, dans l'ordre de la page : ils forment la file. */
  function playFrom(r: SearchResult) {
    const rows = tracks.map(fiche).filter((x): x is TrackListRow => !!x);
    const index = rows.findIndex((row) => row.path === r.path);
    if (rows.length) player.playList(rows, Math.max(0, index), r.library_id);
  }

  function open(r: SearchResult) {
    const lib = r.library_id;
    if (r.result_type === "track" && r.path) playFrom(r);
    else if (r.result_type === "album" && lib) goto(`/library/${lib}/albums/${r.id}`);
    else if (r.result_type === "artist" && lib) goto(`/library/${lib}/artists/${r.id}`);
    else if (r.result_type === "composer" && lib) goto(`/library/${lib}/composers?name=${encodeURIComponent(r.title)}`);
  }

  const playAll = () => tracks[0] && playFrom(tracks[0]);

  function openMenu(e: MouseEvent, r: SearchResult) {
    const track = fiche(r);
    if (track) menu = { x: e.clientX, y: e.clientY, track };
  }

  const typeLabel = (type: string) =>
    $t(type === "track" ? "track_view.kicker" : type === "album" ? "sidebar.album" : type === "composer" ? "composers_view.kicker" : "sidebar.artist");
  const isRound = (type: string) => type === "artist" || type === "composer";
</script>

{#snippet trackRow(r: SearchResult, i: number)}
  {@const f = fiche(r)}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="group grid grid-cols-[28px_44px_minmax(0,1fr)_auto_44px_32px] items-center gap-3 px-2.5 py-2 rounded-xl transition-colors hover:bg-(--rg-hover)"
       ondblclick={() => open(r)}
       oncontextmenu={(e) => { e.preventDefault(); openMenu(e, r); }}>
    <button type="button" onclick={() => open(r)} aria-label={$t("home.play")}
            class="w-7 h-7 flex items-center justify-center rounded-full cursor-pointer text-[13px] tabular-nums text-(--rg-mu)">
      <span class="group-hover:hidden">{i + 1}</span>
      <Icon icon="material-symbols:play-arrow-rounded" width="22" class="hidden group-hover:block text-(--rg-g)" />
    </button>
    {#if r.thumbnail_path}
      <CoverImg path={r.thumbnail_path} alt="" class="w-11 h-11 rounded-lg object-cover" />
    {:else}
      <span class="w-11 h-11 rounded-lg flex items-center justify-center bg-(--rg-s2) text-(--rg-mu)"><Icon icon="material-symbols:music-note-rounded" width="18" /></span>
    {/if}
    <div class="min-w-0">
      <p class="text-[14px] font-semibold truncate text-(--rg-tx)" title={r.title}>{r.title}</p>
      <p class="text-[12.5px] truncate text-(--rg-mu)">{[r.subtitle, f?.album].filter(Boolean).join(" · ")}</p>
    </div>
    <span class="max-md:hidden">
      {#if f?.audio_format}
        <QualityBadge palier={trackTier(f.audio_format, f.bits_per_sample, f.sample_rate)} texte={formatCourt(f.audio_format, f.bits_per_sample, f.sample_rate)} class="px-1.5 py-0.5" />
      {/if}
    </span>
    <span class="text-right text-[13px] tabular-nums text-(--rg-mu)">{f?.duration ? minutesSeconds(f.duration) : ""}</span>
    <button type="button" aria-label={$t("tracks_view.more")} onclick={(e) => openMenu(e, r)} disabled={!f}
            class="w-8 h-8 rounded-lg flex items-center justify-center cursor-pointer opacity-0 group-hover:opacity-100 focus-visible:opacity-100 text-(--rg-mu) hover:text-(--rg-tx) hover:bg-(--rg-s2)">
      <Icon icon="material-symbols:more-horiz" width="20" />
    </button>
  </div>
{/snippet}

{#snippet albumCard(r: SearchResult)}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div role="button" tabindex="0" onclick={() => open(r)} onkeydown={(e) => { if (e.key === "Enter") open(r); }}
       class="group min-w-0 p-2.5 -m-2.5 rounded-2xl cursor-pointer transition-colors hover:bg-(--rg-hover)">
    <div class="relative aspect-square rounded-xl overflow-hidden shadow-[0_8px_24px_rgba(0,0,0,0.18)] bg-(--rg-s2)">
      {#if r.thumbnail_path}
        <CoverImg path={r.thumbnail_path} alt="" class="w-full h-full object-cover transition-transform duration-300 group-hover:scale-[1.03]" />
      {:else}
        <span class="w-full h-full flex items-center justify-center text-(--rg-mu)"><Icon icon="material-symbols:album-outline" width="40" /></span>
      {/if}
    </div>
    <p class="mt-2.5 text-[14px] font-semibold truncate text-(--rg-tx)" title={r.title}>{r.title}</p>
    {#if r.subtitle}<p class="text-[12.5px] truncate text-(--rg-mu)">{r.subtitle}</p>{/if}
  </div>
{/snippet}

{#snippet artistCard(r: SearchResult)}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <div role="button" tabindex="0" onclick={() => open(r)} onkeydown={(e) => { if (e.key === "Enter") open(r); }}
       class="group min-w-0 p-2.5 -m-2.5 rounded-2xl cursor-pointer text-center transition-colors hover:bg-(--rg-hover)">
    <div class="aspect-square rounded-full overflow-hidden mx-auto bg-(--rg-s2) shadow-[0_8px_24px_rgba(0,0,0,0.16)]">
      {#if r.thumbnail_path}
        <CoverImg path={r.thumbnail_path} alt="" class="w-full h-full object-cover" />
      {:else if r.result_type === "composer"}
        <ArtistAvatar name={r.title} deux class="w-full h-full text-[44px] tracking-[-0.02em]" />
      {:else}
        <span class="w-full h-full flex items-center justify-center text-(--rg-mu)"><Icon icon="material-symbols:artist-outline-rounded" width="40" /></span>
      {/if}
    </div>
    <p class="mt-2.5 text-[14px] font-semibold truncate text-(--rg-tx)">{r.title}</p>
    <p class="text-[12.5px] text-(--rg-mu)">{typeLabel(r.result_type)}</p>
  </div>
{/snippet}

{#snippet section(titre: string, count: number, voir: Filtre | null)}
  <div class="flex items-baseline gap-2.5 mb-3.5">
    <h2 class="text-[19px] font-extrabold tracking-[-0.01em] text-(--rg-tx)">{titre}</h2>
    {#if count}<span class="text-sm text-(--rg-mu)">{n(count)}</span>{/if}
    {#if voir}
      <span class="flex-1"></span>
      <button type="button" onclick={() => (filtre = voir)} class="text-[13px] font-semibold cursor-pointer text-(--rg-gtx) hover:underline underline-offset-2">{$t("search.see_all")}</button>
    {/if}
  </div>
{/snippet}

<svelte:head><title>{query ? $t("search.query_quoted", { query }) : $t("search.label")}</title></svelte:head>

<div class="home-maquette flex flex-col h-full">
  <!-- ─── En-tête ─── -->
  <div class="shrink-0 flex flex-wrap items-center gap-x-5 gap-y-4 px-4 md:pl-8 md:pr-14 pt-6 pb-4">
    <div class="w-16 h-16 shrink-0 rounded-2xl border flex items-center justify-center text-(--rg-g)
                bg-(--rg-gbg) border-(--rg-gbd) dark:bg-linear-145 dark:from-[#15402a] dark:to-[#0e2519] max-sm:w-12 max-sm:h-12">
      <Icon icon="material-symbols:search-rounded" width="30" />
    </div>
    <div class="flex-[1_1_240px] min-w-60">
      <p class="text-xs font-bold uppercase tracking-widest text-(--rg-mu)">{$t("search.results_for")}</p>
      <h1 class="mt-0.5 mb-1.5 text-[34px] max-sm:text-2xl font-extrabold tracking-[-0.02em] leading-tight text-(--rg-tx) truncate">
        {$t("search.query_quoted", { query })}
      </h1>
      <div class="flex flex-wrap items-baseline gap-x-4.5 gap-y-1.5 text-sm text-(--rg-mu)">
        <span><b class="font-bold text-(--rg-tx)">{n(tracks.length)}</b> {$t("library.tracks").toLowerCase()}</span>
        <span><b class="font-bold text-(--rg-tx)">{n(albums.length)}</b> {$t("library.albums").toLowerCase()}</span>
        <span><b class="font-bold text-(--rg-tx)">{n(artists.length)}</b> {$t("library.artists").toLowerCase()}</span>
        {#if composers.length}<span><b class="font-bold text-(--rg-tx)">{n(composers.length)}</b> {$t("composers_view.mode_composers").toLowerCase()}</span>{/if}
      </div>
    </div>
    {#if tracks.length}
      <button type="button" onclick={playAll}
              class="h-10 px-4 inline-flex items-center gap-2 rounded-xl cursor-pointer text-sm font-bold bg-(--rg-g) text-(--rg-on-g) hover:brightness-110 transition">
        <Icon icon="material-symbols:play-arrow-rounded" width="20" />{$t("library.play_all")}
      </button>
    {/if}
  </div>

  <!-- ─── Filtres ─── -->
  {#if results.length}
    <div class="shrink-0 pl-4 md:pl-8 pr-4 md:pr-14 py-3 border-t border-(--rg-line)">
      <SegmentedControl variant="discret" label={$t("search.results_for")} value={filtre} onchange={(v) => (filtre = v as Filtre)}
                        options={[
                          { value: "all", label: $t("search.tab_all") },
                          ...(tracks.length ? [{ value: "tracks", label: `${$t("library.tracks")} · ${n(tracks.length)}` }] : []),
                          ...(albums.length ? [{ value: "albums", label: `${$t("library.albums")} · ${n(albums.length)}` }] : []),
                          ...(artists.length ? [{ value: "artists", label: `${$t("library.artists")} · ${n(artists.length)}` }] : []),
                          ...(composers.length ? [{ value: "composers", label: `${$t("composers_view.mode_composers")} · ${n(composers.length)}` }] : []),
                        ]} />
    </div>
  {/if}

  <!-- ─── Résultats ─── -->
  <div class="flex-1 min-h-0 overflow-y-auto scrollbar-app pl-4 md:pl-8 pr-4 md:pr-14 pt-4 pb-16">
    {#if loading && !results.length}
      <PageState chargement message={$t("common.loading")} />
    {:else if !results.length}
      <div class="flex flex-col items-center justify-center text-center py-20">
        <span class="w-16 h-16 rounded-2xl flex items-center justify-center mb-4 bg-(--rg-s2) text-(--rg-mu)">
          <Icon icon="material-symbols:search-off-rounded" width="30" />
        </span>
        <h3 class="text-lg font-bold text-(--rg-tx)">{$t("search.no_result")}</h3>
        <p class="mt-1 text-sm text-(--rg-mu)">{$t("search.no_result_desc")}</p>
      </div>
    {:else if filtre === "all"}
      <!-- Meilleur résultat et premiers morceaux -->
      <div class="grid gap-x-8 gap-y-8 {tracks.length && top?.result_type !== 'track' ? 'lg:grid-cols-[minmax(0,5fr)_minmax(0,7fr)]' : ''} mb-10">
        {#if top}
          <div>
            {@render section($t("search.top_result"), 0, null)}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <div role="button" tabindex="0" onclick={() => open(top)} onkeydown={(e) => { if (e.key === "Enter") open(top); }}
                 class="group relative p-5 rounded-2xl border cursor-pointer transition-colors bg-(--rg-carte) border-(--rg-bd) hover:border-(--rg-bd2)">
              {#if top.thumbnail_path}
                <CoverImg path={top.thumbnail_path} alt="" class="w-28 h-28 object-cover shadow-[0_10px_28px_rgba(0,0,0,0.25)] {isRound(top.result_type) ? 'rounded-full' : 'rounded-xl'}" />
              {:else if top.result_type === "composer"}
                <ArtistAvatar name={top.title} deux class="w-28 h-28 text-[36px]" />
              {:else}
                <span class="w-28 h-28 flex items-center justify-center bg-(--rg-s2) text-(--rg-mu) {isRound(top.result_type) ? 'rounded-full' : 'rounded-xl'}">
                  <Icon icon="material-symbols:album-outline" width="44" />
                </span>
              {/if}
              <p class="mt-4 text-[26px] font-extrabold tracking-[-0.02em] leading-tight truncate text-(--rg-tx)" title={top.title}>{top.title}</p>
              <p class="mt-1.5 flex items-center gap-2 text-sm text-(--rg-mu)">
                <span class="px-2 py-0.5 rounded-full text-[11px] font-bold uppercase tracking-[0.06em] bg-(--rg-s2) text-(--rg-tx2)">{typeLabel(top.result_type)}</span>
                {#if top.subtitle}<span class="truncate">{top.subtitle}</span>{/if}
              </p>
              <span class="absolute right-5 bottom-5 w-12 h-12 rounded-full flex items-center justify-center shadow-lg
                           bg-(--rg-g) text-(--rg-on-g) opacity-0 translate-y-1 transition-all group-hover:opacity-100 group-hover:translate-y-0">
                <Icon icon={top.result_type === "track" ? "material-symbols:play-arrow-rounded" : "material-symbols:arrow-forward-rounded"} width="26" />
              </span>
            </div>
          </div>
        {/if}
        {#if tracks.length && top?.result_type !== "track"}
          <div class="min-w-0">
            {@render section($t("library.tracks"), tracks.length, tracks.length > 5 ? "tracks" : null)}
            {#each tracks.slice(0, 5) as r, i (r.id)}{@render trackRow(r, i)}{/each}
          </div>
        {/if}
      </div>
      {#if tracks.length && top?.result_type === "track"}
        <div class="mb-10">
          {@render section($t("library.tracks"), tracks.length, tracks.length > 8 ? "tracks" : null)}
          {#each tracks.slice(0, 8) as r, i (r.id)}{@render trackRow(r, i)}{/each}
        </div>
      {/if}
      {#if albums.length}
        <div class="mb-10">
          {@render section($t("library.albums"), albums.length, albums.length > 6 ? "albums" : null)}
          <div class="grid grid-cols-[repeat(auto-fill,minmax(168px,1fr))] gap-x-5 gap-y-6">
            {#each albums.slice(0, 6) as r (r.id)}{@render albumCard(r)}{/each}
          </div>
        </div>
      {/if}
      {#if artists.length}
        <div class="mb-10">
          {@render section($t("library.artists"), artists.length, artists.length > 6 ? "artists" : null)}
          <div class="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-x-5 gap-y-6">
            {#each artists.slice(0, 6) as r (r.id)}{@render artistCard(r)}{/each}
          </div>
        </div>
      {/if}
      {#if composers.length}
        <div class="mb-10">
          {@render section($t("composers_view.mode_composers"), composers.length, composers.length > 6 ? "composers" : null)}
          <div class="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-x-5 gap-y-6">
            {#each composers.slice(0, 6) as r (r.id)}{@render artistCard(r)}{/each}
          </div>
        </div>
      {/if}
    {:else if filtre === "tracks"}
      {#each tracks as r, i (r.id)}{@render trackRow(r, i)}{/each}
    {:else if filtre === "albums"}
      <div class="grid grid-cols-[repeat(auto-fill,minmax(168px,1fr))] gap-x-5 gap-y-6">
        {#each albums as r (r.id)}{@render albumCard(r)}{/each}
      </div>
    {:else}
      <div class="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-x-5 gap-y-6">
        {#each filtre === "composers" ? composers : artists as r (r.id)}{@render artistCard(r)}{/each}
      </div>
    {/if}
  </div>
</div>

{#if menu}
  <TrackContextMenu track={menu.track} x={menu.x} y={menu.y} onclose={() => (menu = null)} />
{/if}
