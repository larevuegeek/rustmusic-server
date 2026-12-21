<script lang="ts">
// Page d'un compositeur (tag `composer`), 0.4 : ses albums, ses morceaux ou ses interprètes (`?vue=`), comme un genre.
import Icon from "@iconify/svelte";
import { goto } from "$app/navigation";
import { page } from "$app/state";
import { t, tc, lang } from "$lib/i18n/i18n";
import { formatNumber } from "$lib/utils/format";
import { sendJson } from "$lib/api/json";
import { handleTracksPlay } from "$lib/actions/library/PlayAction";
import { resetTagCache, sortTracks, type SortDir } from "$lib/config/trackColumns";
import { listenDuration } from "$lib/utils/date";
import { sortKey, comparerNaturel, compareYears } from "$lib/utils/sortKey";
import { readLocal, writeLocal } from "$lib/utils/storage";
import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
import ArtistAvatar from "$lib/components/ui/image/ArtistAvatar.svelte";
import DetailPage from "$lib/components/ui/layout/DetailPage.svelte";
import PageState from "$lib/components/ui/layout/PageState.svelte";
import PlayButton from "$lib/components/ui/button/PlayButton.svelte";
import RoundButton from "$lib/components/ui/button/RoundButton.svelte";
import ChipLink from "$lib/components/ui/link/ChipLink.svelte";
import ViewModeSwitch from "$lib/components/ui/input/ViewModeSwitch.svelte";
import SelectionToggle from "$lib/components/ui/selection/SelectionToggle.svelte";
import CollectionContextMenu from "$lib/components/ui/contextmenu/CollectionContextMenu.svelte";
import CollectionBrowser, { type TriAlbums } from "$lib/components/library/common/CollectionBrowser.svelte";
import { filterAlbums, filterTracks, readPageFilters, writePageFilters } from "$lib/utils/pageFilters";
import type { ArtistListRow as Artist } from "$lib/types/response/library";

let { data } = $props();

const libraryId = $derived(data.library.id);
const nom = $derived(data.name);
// Filtres dans l'adresse ; ils resserrent tout, chiffres compris.
const filtres = $derived(readPageFilters(page.url.searchParams, []));
const albumParId = $derived(new Map(data.albums.map((a) => [a.id, a])));
const tracks = $derived(filterTracks(data.tracks, filtres, albumParId));
const isAdmin = $derived(data.me?.user.role === "admin");
const composerHref = (n: string) => `/library/${libraryId}/composers/${encodeURIComponent(n)}`;

let defilement = $state<HTMLDivElement | null>(null);

// Autre compositeur : le cache des tags et le défilement repartent de zéro.
$effect(() => {
  void data.tracks;
  resetTagCache();
  defilement?.scrollTo({ top: 0 });
});

// Le compositeur est aussi un artiste de la bibliothèque : sa photo et un lien vers sa page.
const commeArtiste = $derived(data.artists.find((a) => a.name.trim().toLowerCase() === nom.trim().toLowerCase()) ?? null);
// Sinon sa photo de compositeur : connue, ou cherchée sur Deezer à la première visite
// (les images de compositeurs sont communes au serveur : la recherche est réservée aux administrateurs).
let photoTrouvee = $state<string | null>(null);
$effect(() => {
  const n = nom;
  photoTrouvee = null;
  if (!n || !isAdmin || commeArtiste?.thumbnail_path || data.composer?.thumbnail_path) return;
  let perime = false;
  sendJson<string | null>("/api/covers/composers/fetch", "POST", { name: n }).then(({ result }) => {
    if (!perime) photoTrouvee = result?.data ?? null;
  });
  return () => { perime = true; };
});
const photo = $derived(commeArtiste?.thumbnail_path ?? data.composer?.thumbnail_path ?? photoTrouvee);

// ─── Albums et interprètes (tirés de ses morceaux) ───
const byTitle = (x: string, y: string) => comparerNaturel.compare(sortKey(x), sortKey(y));
// Le dernier tri des albums choisi sur une page de compositeur (#104).
const TRIS_ALBUMS: TriAlbums[] = ["year", "title", "artist"];
const triLu = readLocal("compositeur:triAlbums", "year");
let triAlbums = $state<TriAlbums>(TRIS_ALBUMS.find((k) => k === triLu) ?? "year");
$effect(() => writeLocal("compositeur:triAlbums", triAlbums));
const albumsCompositeur = $derived.by(() => {
  const ids = new Set(data.tracks.map((x) => x.album_id).filter(Boolean));
  return data.albums.filter((a) => ids.has(a.id));
});
const albums = $derived.by(() => {
  return [...filterAlbums(albumsCompositeur, filtres)].sort((x, y) =>
    triAlbums === "title" ? byTitle(x.title, y.title)
    : triAlbums === "artist" ? byTitle(x.artist ?? "", y.artist ?? "") || compareYears(x.year, y.year, false)
    : compareYears(x.year, y.year, false) || byTitle(x.title, y.title));
});
type Vue = "albums" | "morceaux" | "interpretes";
const vue = $derived.by((): Vue => {
  const v = page.url.searchParams.get("vue");
  return v === "morceaux" || v === "interpretes" || v === "albums" ? v : albums.length ? "albums" : "morceaux";
});
function setView(v: string) {
  const url = new URL(page.url.href);
  url.searchParams.set("vue", v);
  goto(url.pathname + url.search, { replaceState: true, noScroll: true, keepFocus: true });
}

// Les plus présents d'abord, sans le compositeur lui-même.
const interpretes = $derived.by((): Artist[] => {
  const n = new Map<string, number>();
  for (const x of tracks) if (x.artist_id && x.artist_id !== commeArtiste?.id) n.set(x.artist_id, (n.get(x.artist_id) ?? 0) + 1);
  const parId = new Map(data.artists.map((a) => [a.id, a]));
  return [...n.entries()].sort((a, b) => b[1] - a[1]).map(([id]) => parId.get(id)).filter((a): a is Artist => !!a);
});

const plural = (n: number, un: string, n_: string) => $tc(n, un, n_);
const duree = $derived(tracks.reduce((s, x) => s + (x.duration ?? 0), 0));

// ─── Tous les titres (affichés par lots de 200) ───
let tri = $state<string>("album");
let sens = $state<SortDir>("asc");
const tries = $derived(sortTracks(tracks, tri, sens));
let menu = $state<{ x: number; y: number } | null>(null);
</script>

{#snippet portrait(taille: string, texte: string)}
  <div class="relative {taille} shrink-0 rounded-full overflow-hidden bg-(--rg-s2) shadow-[0_24px_60px_rgba(0,0,0,0.3)] dark:shadow-[0_24px_60px_rgba(0,0,0,0.55)]">
    {#if photo}
      <CoverImg path={photo} alt={nom} class="w-full h-full" />
    {:else}
      <ArtistAvatar name={nom} deux class="w-full h-full tracking-[-0.02em] {texte}" />
    {/if}
  </div>
{/snippet}

{#if data.failed || data.tracks.length === 0}
  <PageState icon="material-symbols:music-note-rounded" message={$t("composers_view.error")}
             lien={{ href: `/library/${libraryId}/artists?mode=composers`, label: $t("composers_view.back") }} />

{:else}
<DetailPage bind:defilement image={photo ?? albums[0]?.cover_url ?? null} retourHref={`/library/${libraryId}/artists?mode=composers`} retourLabel={$t("composers_view.back")}
            playLabel={$t("artist_view.play_all")} onplay={() => handleTracksPlay(tries, false, libraryId)}>
  {#snippet mini()}
    {@render portrait("w-8.5 h-8.5", "text-[12px]")}
    <b class="truncate text-[15px] text-(--rg-tx)">{nom}</b>
  {/snippet}
  {#snippet barre()}<ViewModeSwitch class="bg-(--rg-carte)/80" /><SelectionToggle />{/snippet}

    <!-- ─── En-tête ─── -->
    <div class="relative flex flex-wrap items-end gap-8 pt-3 pb-7">
      {@render portrait("w-55 h-55 @max-[760px]:w-40 @max-[760px]:h-40", "text-[80px] @max-[760px]:text-[56px]")}

      <div class="flex-[1_1_320px] min-w-0 flex flex-col gap-3">
        <div class="flex items-center gap-2 text-xs font-bold tracking-[0.1em] uppercase text-(--rg-tx2)">
          <Icon icon="material-symbols:music-note-rounded" width="15" class="text-(--rg-g)" />{$t("composers_view.kicker")}
        </div>
        <h1 class="max-w-[1100px] font-extrabold leading-[1.12] tracking-[-0.03em] text-balance line-clamp-2 text-(--rg-tx)
                   {nom.length > 24 ? 'text-[56px] @max-[760px]:text-[34px]' : 'text-[72px] @max-[760px]:text-[44px]'}" title={nom}>{nom}</h1>

        <div class="flex flex-wrap items-center gap-x-3 gap-y-2 text-[15px] text-(--rg-mu)">
          {#if albums.length}
            <span><b class="font-bold text-(--rg-tx)">{formatNumber(albums.length)}</b> {plural(albums.length, "library_head.albums_one", "library_head.albums_n")}</span>
            <span class="text-(--rg-mu2)">·</span>
          {/if}
          <span><b class="font-bold text-(--rg-tx)">{formatNumber(tracks.length)}</b> {plural(tracks.length, "library_head.tracks_one", "library_head.tracks_n")}</span>
          {#if interpretes.length}
            <span class="text-(--rg-mu2)">·</span>
            <span><b class="font-bold text-(--rg-tx)">{formatNumber(interpretes.length)}</b> {plural(interpretes.length, "composers_view.performers_one", "composers_view.performers_n")}</span>
          {/if}
          {#if duree}
            <span class="text-(--rg-mu2)">·</span>
            <span>{listenDuration(duree, $t)}</span>
          {/if}
        </div>

        <div class="flex flex-wrap items-center gap-2.5 mt-2">
          <PlayButton label={$t("artist_view.play_all")} disabled={!tracks.length} onclick={() => handleTracksPlay(tries, false, libraryId)} />
          <RoundButton icon="material-symbols:shuffle-rounded" title={$t("album_view.shuffle")} disabled={!tracks.length} onclick={() => handleTracksPlay(tracks, true, libraryId)} />
          <RoundButton icon="material-symbols:more-horiz" title={$t("album_view.more")}
                       onclick={(e) => { const r = (e.currentTarget as HTMLElement).getBoundingClientRect(); menu = { x: r.left, y: r.bottom + 6 }; }} />
          {#if commeArtiste}
            <span class="ml-1.5 @max-[760px]:ml-0">
              <ChipLink href={`/library/${libraryId}/artists/${commeArtiste.id}`} icon="material-symbols:person-outline-rounded"
                        label={$t("composers_view.artist_page")} title={commeArtiste.name} />
            </span>
          {/if}
          <!-- Les interprètes, nommés comme tels : sans libellé, on les prenait pour des genres ou des homonymes. -->
          {#if interpretes.length}
            <div class="flex flex-wrap items-center gap-1.5 ml-1.5 @max-[760px]:ml-0">
              <span class="mr-0.5 text-[12.5px] text-(--rg-mu)">{$t("composers_view.performed_by")}</span>
              {#each interpretes.slice(0, 3) as a (a.id)}<ChipLink href={`/library/${libraryId}/artists/${a.id}`} label={a.name} title={$t("composers_view.performer_title")} />{/each}
              {#if interpretes.length > 3}
                <ChipLink href={`${composerHref(nom)}?vue=interpretes`} label={`+${formatNumber(interpretes.length - 3)}`} title={$t("composers_view.performers")} />
              {/if}
            </div>
          {/if}
        </div>
      </div>
    </div>

    <!-- ─── Albums, morceaux ou interprètes ─── -->
    <CollectionBrowser {libraryId} {vue} onvue={setView} cle={nom} bascule="onglets"
                       filtres={{ value: filtres, onchange: (f) => writePageFilters(f), axis: [], albums: albumsCompositeur, tracks: data.tracks, albumById: albumParId }} vueArtistes="interpretes"
                       vues={[
                         { value: "albums", label: $t("library.albums"), icon: "material-symbols:album-outline-rounded", count: albums.length },
                         { value: "morceaux", label: $t("library.tracks"), icon: "material-symbols:music-note-rounded", count: tracks.length },
                         { value: "interpretes", label: $t("composers_view.performers"), icon: "material-symbols:mic-external-on-outline-rounded", count: interpretes.length },
                       ]}
                       {albums} bind:triAlbums artistes={interpretes} artistesDesc={$t("composers_view.performers_desc")}
                       tracks={tries} bind:tri bind:sens vide={$t("composers_view.empty")}
                       tris={[
                         { value: "album", label: $t("composers_view.sort_album") },
                         { value: "title", label: $t("artist_view.sort_title") },
                         { value: "artist", label: $t("genre_view.sort_artist") },
                         { value: "year", label: $t("artist_view.sort_year") },
                       ]} />
</DetailPage>

{#if menu}
  <CollectionContextMenu title={nom} type="composer" loadTracks={async () => tries} onshuffle={() => handleTracksPlay(tracks, true, libraryId)}
                         x={menu.x} y={menu.y} onclose={() => (menu = null)} {libraryId} />
{/if}
{/if}
