<script lang="ts">
// Fiche d'un mix, comme celle d'un genre ou d'une période : mosaïque du tirage du jour et
// chiffres, ce que contient le tirage (genres, époques, qualité), puis ses morceaux, ses
// albums ou ses artistes (`?vue=`). Le tirage est celui des cartes (même cache du jour).
import { page } from "$app/state";
import { goto } from "$app/navigation";
import { untrack } from "svelte";
import Icon from "@iconify/svelte";
import { t, tc, lang } from "$lib/i18n/i18n";
import { formatNumber } from "$lib/utils/format";
import { formatDayMonth, listenDuration } from "$lib/utils/date";
import { genreBars, eraBars, yearSpan } from "$lib/utils/trackBreakdown";
import { versions } from "$lib/stores/library/versions.store";
import { trackTier, type PalierPiste } from "$lib/utils/audioFormat";
import { resetTagCache, sortTracks, type SortDir } from "$lib/config/trackColumns";
import { findMix } from "$lib/config/mixes";
import { draw, preview, renew, generationMix } from "$lib/stores/mix/mix.store";
import { selectionStore } from "$lib/stores/library/selection.store";
import { actionsMix, playMix } from "$lib/actions/mix/MixAction";
import { handleTracksPlay } from "$lib/actions/library/PlayAction";
import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
import DetailPage from "$lib/components/ui/layout/DetailPage.svelte";
import PageState from "$lib/components/ui/layout/PageState.svelte";
import PlayButton from "$lib/components/ui/button/PlayButton.svelte";
import RoundButton from "$lib/components/ui/button/RoundButton.svelte";
import ChipLink from "$lib/components/ui/link/ChipLink.svelte";
import Menu from "$lib/components/ui/menu/Menu.svelte";
import MenuItem from "$lib/components/ui/menu/MenuItem.svelte";
import ViewModeSwitch from "$lib/components/ui/input/ViewModeSwitch.svelte";
import SelectionToggle from "$lib/components/ui/selection/SelectionToggle.svelte";
import CollectionBrowser from "$lib/components/library/common/CollectionBrowser.svelte";
import BarsCard from "$lib/components/library/common/BarsCard.svelte";
import type { AlbumListRow as Album, ArtistListRow as Artist, TrackListRow } from "$lib/types/response/library";
import type { Playlist } from "$lib/types/response/playlist";
import type { Axis } from "$lib/utils/listFilters";
import { filterAlbums, filterTracks, readPageFilters, writePageFilters } from "$lib/utils/pageFilters";

let { data } = $props();

const libraryId = $derived(data.library.id);
const mix = $derived(findMix(data.cle, data.mixGenres, data.allAlbums, data.hires, (page.data.playlists ?? []) as Playlist[], $t));
// Les filtres proposés : pas l'axe du mix (son genre, sa décennie, le Hi-Res).
const axesMix = $derived.by((): Axis[] => {
  const kind = mix && "kind" in mix.source ? mix.source.kind : null;
  return kind === "genre" ? ["genre"] : kind === "decennie" ? ["period"] : kind === "hires" ? ["quality"] : [];
});
const filtres = $derived(readPageFilters(page.url.searchParams, axesMix));
const albumParId = $derived(new Map(data.allAlbums.map((a) => [a.id, a])));

// ─── Le tirage du jour (rejoué après « Nouveau tirage ») ───
let liste = $state<TrackListRow[] | null>(null);
$effect(() => {
  void $generationMix;
  const m = mix;
  if (!m) return;
  const id = libraryId;
  let perime = false;
  untrack(() => draw(id, m.cle, m.source)).then((l) => { if (!perime) liste = l; });
  return () => { perime = true; };
});
const tirage = $derived($versions.onMain(liste ?? []));
const tracks = $derived(filterTracks(tirage, filtres, albumParId));

let defilement = $state<HTMLDivElement | null>(null);
// Un autre mix : la sélection, le cache des tags et le défilement repartent de zéro.
$effect(() => {
  void data.cle;
  untrack(() => {
    liste = null;
    selectionStore.stop();
    resetTagCache();
    defilement?.scrollTo({ top: 0 });
  });
});

// ─── Albums et artistes du tirage, les plus présents d'abord ───
function parPresence<T extends { id: string }>(cles: (string | null)[], tous: T[]): { item: T; n: number }[] {
  const n = new Map<string, number>();
  for (const c of cles) if (c) n.set(c, (n.get(c) ?? 0) + 1);
  const parId = new Map(tous.map((x) => [x.id, x]));
  return [...n.entries()]
    .sort((a, b) => b[1] - a[1])
    .map(([id, k]) => ({ item: parId.get(id)!, n: k }))
    .filter((x) => !!x.item);
}
const albumsTirage = $derived(parPresence<Album>(tirage.map((x) => x.album_id), data.allAlbums).map((x) => x.item));
const albums = $derived(filterAlbums(albumsTirage, filtres));
const artistes = $derived(parPresence<Artist>(tracks.map((x) => x.artist_id), data.allArtists).map((x) => x.item));

const vue = $derived.by(() => {
  const v = page.url.searchParams.get("vue");
  return v === "albums" || v === "artistes" ? v : "morceaux";
});
function setVue(v: string) {
  const url = new URL(page.url.href);
  url.searchParams.set("vue", v);
  goto(url.pathname + url.search, { replaceState: true, noScroll: true, keepFocus: true });
}

// L'ordre du tirage d'abord (« tirage » n'est pas une colonne : la liste reste telle quelle).
let tri = $state<string>("tirage");
let sens = $state<SortDir>("asc");
const tries = $derived(sortTracks(tracks, tri, sens));

// ─── Chiffres ───
const apercu = $derived(liste ? preview(liste, $t) : null);
const pochettes = $derived(apercu?.pochettes ?? []);
const plural = (n: number, un: string, n_: string) => $tc(n, un, n_);
const duree = $derived(tracks.reduce((s, x) => s + (x.duration ?? 0), 0));
const periode = $derived(yearSpan(tracks));
const jour = $derived(formatDayMonth(new Date(), $lang));

// ─── Dans ce tirage : genres, époques, qualité ───
const genres = $derived(genreBars(tracks, libraryId));
const epoques = $derived(eraBars(tracks, libraryId, $t, $t("mix_view.undated")));
const PALIERS: { cle: PalierPiste; label: string; couleur: string }[] = [
  { cle: "dsd", label: "track_view.q_dsd", couleur: "oklch(0.7 0.17 300)" },
  { cle: "hires", label: "track_view.q_hires", couleur: "var(--rg-g)" },
  { cle: "lossless", label: "track_view.q_lossless", couleur: "oklch(0.68 0.13 235)" },
  { cle: "lossy", label: "track_view.q_lossy", couleur: "var(--rg-mu2)" },
];
const qualite = $derived.by(() => {
  const n: Record<PalierPiste, number> = { dsd: 0, hires: 0, lossless: 0, lossy: 0 };
  for (const x of tracks) n[trackTier(x.audio_format, x.bits_per_sample, x.sample_rate)]++;
  return PALIERS.map((p) => ({ ...p, n: n[p.cle] })).filter((p) => p.n > 0);
});
const pct = (n: number) => (tracks.length ? (n / tracks.length) * 100 : 0);

let menu = $state(false);
const h = $derived(mix?.h ?? 150);
</script>

<!-- Mosaïque du mix : quatre pochettes du tirage, une seule, ou la teinte du mix. -->
{#snippet mosaique(taille: string, texte: string)}
  <div class="relative {taille} shrink-0 rounded-[14px] overflow-hidden isolate bg-(--rg-bg)
              shadow-[0_24px_60px_rgba(0,0,0,0.3)] dark:shadow-[0_24px_60px_rgba(0,0,0,0.55)]" style="--h: {h}">
    {#if liste === null}
      <div class="absolute inset-0 bg-neutral-200 dark:bg-white/6 animate-pulse"></div>
    {:else if pochettes.length >= 4}
      <div class="absolute inset-0 grid grid-cols-2 grid-rows-2 gap-0.5">
        {#each pochettes as p (p)}<CoverImg path={p} size="thumb" alt="" class="w-full h-full object-cover" />{/each}
      </div>
    {:else if pochettes.length > 0}
      <CoverImg path={pochettes[0]} alt="" class="absolute inset-0 w-full h-full object-cover" />
    {:else}
      <div class="bande-teintee absolute inset-0 flex items-end p-[8%]">
        <span class="{texte} font-black tracking-[-0.04em] leading-none text-white">{mix?.court ?? ""}</span>
      </div>
    {/if}
    <span class="absolute inset-0 rounded-[14px] ring-1 ring-inset ring-black/5 dark:ring-white/6 pointer-events-none"></span>
  </div>
{/snippet}


{#if !mix}
  <PageState icon="material-symbols:auto-awesome-motion-outline-rounded" message={$t("mix_view.page_error")} lien={{ href: `/library/${libraryId}/mixes`, label: $t("mix_view.all") }} />

{:else}
<DetailPage bind:defilement image={pochettes[0] ?? null} retourHref={`/library/${libraryId}/mixes`} retourLabel={$t("mix_view.all")}
            playLabel={$t("mix_view.play")} onplay={() => playMix(tracks, libraryId)}>
  {#snippet mini()}
    {@render mosaique("w-8.5 h-8.5 rounded-[7px]!", "text-[11px]")}
    <b class="truncate text-[15px] text-(--rg-tx)">{mix.nom}</b>
  {/snippet}
  {#snippet barre()}<ViewModeSwitch class="bg-(--rg-carte)/80" /><SelectionToggle />{/snippet}

    <!-- ─── En-tête ─── -->
    <div class="relative flex flex-wrap items-end gap-8 pt-3 pb-7" style="--h: {h}">
      {@render mosaique("w-55 h-55 @max-[760px]:w-40 @max-[760px]:h-40", "text-[64px] @max-[760px]:text-[46px]")}

      <div class="flex-[1_1_320px] min-w-0 flex flex-col gap-3">
        <div class="flex items-center gap-2 text-xs font-bold tracking-[0.1em] uppercase text-(--rg-tx2)">
          <span class="w-5 h-0.75 rounded-full bg-[oklch(0.7_0.15_var(--h))]"></span>{mix.type}
        </div>
        <h1 class="max-w-[1100px] font-extrabold leading-[1.12] tracking-[-0.03em] text-balance line-clamp-2 text-(--rg-tx)
                   {mix.nom.length > 24 ? 'text-[56px] @max-[760px]:text-[34px]' : 'text-[72px] @max-[760px]:text-[44px]'}" title={mix.nom}>{mix.nom}</h1>
        {#if mix.aide && mix.aide !== mix.nom}<p class="text-[15px] text-(--rg-tx2)">{mix.aide}</p>{/if}

        <div class="flex flex-wrap items-center gap-x-3 gap-y-2 text-[15px] text-(--rg-mu)">
          {#if liste}
            <span><b class="font-bold text-(--rg-tx)">{formatNumber(tracks.length)}</b> {plural(tracks.length, "library_head.tracks_one", "library_head.tracks_n")}</span>
            {#if albums.length}
              <span class="text-(--rg-mu2)">·</span>
              <span><b class="font-bold text-(--rg-tx)">{formatNumber(albums.length)}</b> {plural(albums.length, "library_head.albums_one", "library_head.albums_n")}</span>
            {/if}
            {#if artistes.length}
              <span class="text-(--rg-mu2)">·</span>
              <span><b class="font-bold text-(--rg-tx)">{formatNumber(artistes.length)}</b> {plural(artistes.length, "library_head.artists_one", "library_head.artists_n")}</span>
            {/if}
            {#if duree}
              <span class="text-(--rg-mu2)">·</span>
              <span>{listenDuration(duree, $t)}</span>
            {/if}
            {#if periode}
              <span class="text-(--rg-mu2)">·</span>
              <span>{periode}</span>
            {/if}
          {:else}
            <span class="h-4 w-64 rounded bg-neutral-200 dark:bg-white/6 animate-pulse"></span>
          {/if}
        </div>
        <p class="text-[13px] text-(--rg-mu2)">{$t("mix_view.drawn_on", { date: jour })}</p>

        <div class="flex flex-wrap items-center gap-2.5 mt-2">
          <PlayButton label={$t("mix_view.play")} disabled={!tracks.length} onclick={() => playMix(tracks, libraryId)} />
          <RoundButton icon="material-symbols:shuffle-rounded" title={$t("album_view.shuffle")} disabled={!tracks.length} onclick={() => handleTracksPlay(tracks, true, libraryId)} />
          <RoundButton icon="material-symbols:refresh-rounded" title={$t("mix_view.redraw")} onclick={() => renew(libraryId, mix.cle)} />
          <div class="relative">
            <RoundButton icon="material-symbols:more-horiz" title={$t("mix_view.actions")} onclick={() => (menu = !menu)} />
            <Menu bind:open={menu} align="left" class="w-60">
              {#each actionsMix(mix, libraryId) as action (action.libelle)}
                <MenuItem icon={action.icone} danger={action.danger} onclick={() => { menu = false; action.agir(tracks); }}>{action.libelle}</MenuItem>
              {/each}
            </Menu>
          </div>
          {#if artistes.length}
            <div class="flex flex-wrap gap-1.5 ml-1.5 @max-[760px]:ml-0">
              {#each artistes.slice(0, 3) as a (a.id)}<ChipLink href={`/library/${libraryId}/artists/${a.id}`} label={a.name} title={$t("genre_view.artist_title")} />{/each}
            </div>
          {/if}
        </div>
      </div>
    </div>

    <!-- ─── Dans ce tirage ─── -->
    {#if tracks.length}
      <div class="pb-8">
        <h2 class="text-[22px] font-extrabold tracking-[-0.01em] text-(--rg-tx) mb-4">{$t("mix_view.composition")}</h2>
        <div class="grid grid-cols-3 @max-[1100px]:grid-cols-2 @max-[700px]:grid-cols-1 gap-4">
          {#if genres.length}<BarsCard titre={$t("library.genres")} icone="material-symbols:sell-outline-rounded" barres={genres} total={tracks.length} />{/if}
          {#if epoques.length}<BarsCard titre={$t("mix_view.eras")} icone="material-symbols:calendar-month-outline-rounded" barres={epoques} total={tracks.length} />{/if}
          {#if qualite.length}
            <section class="rounded-2xl border border-(--rg-bd) bg-(--rg-carte) p-4.5 flex flex-col gap-3 min-w-0">
              <h3 class="flex items-center gap-2 text-[13px] font-bold uppercase tracking-[0.08em] text-(--rg-tx2)">
                <Icon icon="material-symbols:high-quality-outline-rounded" width="17" class="text-(--rg-mu)" />{$t("library.quality")}
              </h3>
              <!-- Une barre empilée, puis la légende. -->
              <div class="flex h-2.5 rounded-full overflow-hidden bg-(--rg-s2) gap-px">
                {#each qualite as q (q.cle)}<i class="block h-full" style="width: {pct(q.n)}%; background: {q.couleur}"></i>{/each}
              </div>
              <ul class="flex flex-col gap-2">
                {#each qualite as q (q.cle)}
                  <li class="flex items-center justify-between gap-3 text-[13px]">
                    <span class="flex items-center gap-2 min-w-0 font-semibold text-(--rg-tx)">
                      <span class="w-2.5 h-2.5 shrink-0 rounded-full" style="background: {q.couleur}"></span><span class="truncate">{$t(q.label)}</span>
                    </span>
                    <span class="shrink-0 tabular-nums text-(--rg-mu)">{formatNumber(q.n)} · {formatNumber(pct(q.n), 0)} %</span>
                  </li>
                {/each}
              </ul>
            </section>
          {/if}
        </div>
      </div>
    {/if}

    <!-- ─── Morceaux, albums ou artistes ─── -->
    {#if liste === null}
      <PageState chargement message={$t("mix_view.play")} />
    {:else}
      <CollectionBrowser {libraryId} {vue} onvue={setVue} cle={mix.cle}
                         filtres={{ value: filtres, onchange: (f) => writePageFilters(f), axis: axesMix, albums: albumsTirage, tracks: tirage, albumById: albumParId }}
                         vues={[
                           { value: "morceaux", label: $t("library.tracks"), icon: "material-symbols:music-note-rounded", count: tracks.length },
                           { value: "albums", label: $t("library.albums"), icon: "material-symbols:album-outline-rounded", count: albums.length },
                           { value: "artistes", label: $t("library.artists"), icon: "material-symbols:person-outline-rounded", count: artistes.length },
                         ]}
                         {albums} {artistes} artistesDesc={$t("mix_view.page_artists_desc")}
                         tracks={tries} bind:tri bind:sens triDescendant={["year", "created_at"]} vide={$t("mix_view.page_empty")}
                         tris={[
                           { value: "tirage", label: $t("mix_view.sort_draw") },
                           { value: "title", label: $t("artist_view.sort_title") },
                           { value: "artist", label: $t("genre_view.sort_artist") },
                           { value: "year", label: $t("artist_view.sort_year") },
                         ]} />
    {/if}
</DetailPage>
{/if}
