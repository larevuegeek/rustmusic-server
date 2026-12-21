<script lang="ts">
// Fiche d'un morceau (0.4) : en-tête teinté par la pochette, audio et tags, album et
// artiste, fichier, le reste de l'album.
import Icon from "@iconify/svelte";
import { untrack } from "svelte";
import { page } from "$app/state";
import { goto, invalidateAll } from "$app/navigation";
import { t, tc, lang } from "$lib/i18n/i18n";
import { sendJson } from "$lib/api/json";
import { liked } from "$lib/stores/playlist/like.store";
import { settingsStore } from "$lib/stores/settings/settings.store";
import { player } from "$lib/stores/player/player.store";
import { popinStore } from "$lib/stores/ui/popin/popin.store";
import { toasts } from "$lib/stores/ui/popin/toast/toast.store";
import { formatLongDate, ilYA, listenDuration, parseServerDate } from "$lib/utils/date";
import { formatSize, formatNumber } from "$lib/utils/format";
import { discOrder } from "$lib/utils/sortKey";
import { rowsForPaths } from "$lib/utils/trackLocation";
import { bestQuality, dsdLabel, isDsdFormat, minutesSeconds, trackTier } from "$lib/utils/audioFormat";
import DetailPage from "$lib/components/ui/layout/DetailPage.svelte";
import PageState from "$lib/components/ui/layout/PageState.svelte";
import PlayButton from "$lib/components/ui/button/PlayButton.svelte";
import RoundButton from "$lib/components/ui/button/RoundButton.svelte";
import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
import ImgZoom from "$lib/components/ui/tools/ImgZoom.svelte";
import QualityBadge from "$lib/components/ui/text/QualityBadge.svelte";
import StarRating from "$lib/components/ui/rating/StarRating.svelte";
import TrackContextMenu from "$lib/components/ui/contextmenu/TrackContextMenu.svelte";
import ComposerLinks from "$lib/components/library/composer/ComposerLinks.svelte";
import AlbumTrackRow from "$lib/components/library/album/AlbumTrackRow.svelte";
import TrackColumns from "$lib/components/library/common/TrackColumns.svelte";
import TagEditor from "$lib/components/tags/TagEditor.svelte";
import { filePath, isCueTrack, splitPath } from "$lib/utils/trackPath";
import type { TrackListRow } from "$lib/types/response/library";
import { playStats, withPlayStats } from "$lib/stores/library/playStats.store";

let { data } = $props();

const libraryId = $derived(data.library.id);
// Compteur d'écoutes à jour pendant la lecture, sans recharger la fiche (0.4).
const track = $derived(data.track && withPlayStats(data.track, $playStats));
const credits = $derived(data.credits);
const album = $derived(data.album);
const artiste = $derived(data.artist);
// Réécrire les fichiers du serveur est réservé aux administrateurs.
const isAdmin = $derived(page.data.me?.user.role === "admin");

let defilement = $state<HTMLDivElement | null>(null);
let menu = $state<{ x: number; y: number } | null>(null);

// Un autre morceau (précédent, suivant) : on repart du haut de la fiche.
$effect(() => {
  void track?.id;
  untrack(() => defilement?.scrollTo({ top: 0 }));
});

// ─── L'album dans l'ordre du disque (numéros absents : ordre naturel des fichiers) ───
const ordreAlbum = $derived([...data.albumTracks].sort(discOrder));
const rang = $derived(track ? ordreAlbum.findIndex((x) => x.id === track.id) : -1);
const precedent = $derived(rang > 0 ? ordreAlbum[rang - 1].id : null);
const suivant = $derived(rang >= 0 && rang < ordreAlbum.length - 1 ? ordreAlbum[rang + 1].id : null);
// La version « liste » du morceau porte les tags complets et l'id d'artiste.
const courante = $derived(rang >= 0 ? ordreAlbum[rang] : null);
const artisteId = $derived(courante?.artist_id ?? credits[0]?.artist_id ?? null);

// Sans pochette embarquée dans le fichier, celle de l'album : l'en-tête n'est plus vide.
const pochette = $derived(track?.thumbnail_path ?? album?.cover_url ?? track?.cover_url ?? courante?.thumbnail_path ?? null);

// Portrait : connu, sinon demandé à Deezer comme sur la fiche artiste (les portraits sont
// communs au serveur : seul un administrateur peut les chercher), si le réglage le permet (0.4).
let portraitCharge = $state<{ id: string; url: string | null } | null>(null);
const portrait = $derived(artisteId ? (artiste?.thumbnail_path ?? (portraitCharge?.id === artisteId ? portraitCharge.url : null)) : null);
$effect(() => {
  const ida = artisteId;
  const nom = artiste?.name ?? credits[0]?.name ?? track?.artist ?? null;
  if (!ida || !nom || !isAdmin || untrack(() => portrait) || $settingsStore.auto_download_artist_images === "false") return;
  untrack(() => {
    if (portraitCharge?.id === ida) return;
    portraitCharge = { id: ida, url: null };
    sendJson<string | null>(`/api/covers/artists/${ida}/fetch`, "POST", { name: nom, library_id: Number(page.params.id) }).then(({ result }) => {
      if (portraitCharge?.id === ida) portraitCharge = { id: ida, url: result?.data ?? null };
    });
  });
});

/** Le jeu complet des tags (colonne `tags`, JSON) : champs connus et tags personnalisés. */
function readFileTags(json: string | null | undefined): { champs: Record<string, unknown>; perso: Map<string, string> } | null {
  if (!json) return null;
  try {
    const champs = JSON.parse(json) as Record<string, unknown>;
    const brut = (champs.custom_tags ?? []) as [string, string][];
    return { champs, perso: new Map(brut.map(([k, v]) => [String(k).toUpperCase(), String(v)])) };
  } catch {
    return null;
  }
}

// Tags complets : compositeur, totaux de pistes et de disques, label.
const tags = $derived.by(() => {
  const vide = { compositeur: null as string | null, totalPistes: null as number | null, totalDisques: null as number | null, label: null as string | null };
  const tg = readFileTags(courante?.tags);
  if (!tg) return vide;
  const { champs: d, perso } = tg;
  const positiveInt = (v: unknown) => (Number(v) > 0 ? Number(v) : null);
  return {
    compositeur: (d.composer as string) || perso.get("COMPOSER") || null,
    totalPistes: positiveInt(d.total_tracks) ?? positiveInt(perso.get("TRACKTOTAL")) ?? positiveInt(perso.get("TOTALTRACKS")),
    totalDisques: positiveInt(d.total_discs) ?? positiveInt(perso.get("DISCTOTAL")) ?? positiveInt(perso.get("TOTALDISCS")),
    label: (d.publisher as string) || perso.get("LABEL") || perso.get("ORGANIZATION") || null,
  };
});
const numero = $derived(track?.track_number ?? (rang >= 0 ? rang + 1 : null));
const totalPistes = $derived(tags.totalPistes ?? (ordreAlbum.length || null));

// ─── Affichage ───
const longDate = (d: string | null | undefined) => {
  if (!d) return null;
  const x = parseServerDate(d);
  return !x ? null : formatLongDate(x, $lang);
};
const khz = (r: number) => `${(r / 1000).toLocaleString($lang, { maximumFractionDigits: 1 })} kHz`;
const formatDsdRate = (r: number | null) => (r ? `${(r / 1_000_000).toLocaleString($lang, { minimumFractionDigits: 2, maximumFractionDigits: 2 })} MHz` : "?");
const aime = $derived(track ? $liked.paths.has(track.path) : false);
const qualite = $derived(track ? bestQuality([track]) : null);
const dsd = $derived(!!track && (track.bits_per_sample === 1 || isDsdFormat(track.audio_format)));

// Résumé de la qualité : intitulé, détail et palier.
const resume = $derived.by(() => {
  if (!track) return null;
  const f = (track.audio_format ?? track.extension ?? "").toUpperCase();
  const palier = trackTier(track.audio_format, track.bits_per_sample, track.sample_rate);
  if (dsd) return { palier, titre: $t("track_view.q_dsd"), detail: `${dsdLabel(track.sample_rate)} · ${formatDsdRate(track.sample_rate)}`, niveau: "HI-RES" };
  const reso = track.bits_per_sample && track.sample_rate ? `${track.bits_per_sample} bit / ${khz(track.sample_rate)}` : "";
  if (palier === "hires") return { palier, titre: $t("track_view.q_hires"), detail: `${f} ${$t("track_view.lossless_word")} · ${reso}`, niveau: "HI-RES" };
  if (palier === "lossless") {
    const cd = track.bits_per_sample === 16 && track.sample_rate === 44100;
    return { palier, titre: $t(cd ? "track_view.q_cd" : "track_view.q_lossless"), detail: [`${f} ${$t("track_view.lossless_word")}`, reso].filter(Boolean).join(" · "), niveau: "LOSSLESS" };
  }
  return { palier, titre: $t("track_view.q_lossy"), detail: [`${f} ${$t("track_view.lossy_word")}`, track.bitrate ? `${formatNumber(track.bitrate)} kb/s` : ""].filter(Boolean).join(" · "), niveau: "LOSSY" };
});

const channelsLabel = (c: number | null) => (c === 1 ? $t("track_view.mono") : c === 2 ? $t("track_view.stereo") : c === 6 ? "5.1" : c === 8 ? "7.1" : c ? `${c} ch` : "—");
const audio = $derived(track ? [
  { l: "track_view.duration", v: track.duration ? minutesSeconds(track.duration) : "—" },
  { l: "track_view.format", v: (track.audio_format ?? track.extension ?? "—").toUpperCase() },
  { l: "track_view.bitrate", v: track.bitrate ? `${formatNumber(track.bitrate)} kb/s` : "—" },
  { l: "track_view.sample_rate", v: track.sample_rate ? (dsd ? formatDsdRate(track.sample_rate) : khz(track.sample_rate)) : "—" },
  { l: "track_view.resolution", v: track.bits_per_sample ? `${track.bits_per_sample} bit` : "—" },
  { l: "track_view.channels", v: channelsLabel(track.channels) },
  { l: "track_view.size", v: formatSize(track.file_size ?? track.size ?? 0) },
  { l: "track_view.plays", v: formatNumber(track.play_count ?? 0), discret: !track.play_count },
] : []);

const ecoute = $derived.by(() => {
  if (!track?.play_count) return $t("track_view.never_played");
  const fois = $tc(track.play_count, "track_view.played_once", "track_view.played_n", { n: formatNumber(track.play_count) });
  return track.last_played_at ? `${fois} · ${ilYA(track.last_played_at, $lang)}` : fois;
});

// Dossier et nom du fichier, le second mis en avant.
const chemin = $derived(splitPath(track?.path ?? ""));
// Le dossier dans l'explorateur de la bibliothèque : l'« Afficher dans l'explorateur » du web.
const lienDossier = $derived(chemin.dossier ? `/library/${libraryId}/folders?path=${encodeURIComponent(chemin.dossier.replace(/[\\/]$/, ""))}` : null);

// ─── Actions ───
/** La fiche du lecteur : la ligne d'album si on l'a, sinon demandée par chemin. */
async function row(): Promise<TrackListRow | null> {
  if (courante) return courante;
  return track ? ((await rowsForPaths([track.path]))[0] ?? null) : null;
}

async function play() {
  if (!track) return;
  if (ordreAlbum.length && rang >= 0) {
    player.playList(ordreAlbum, rang, libraryId);
    return;
  }
  const r = await row();
  if (r) player.playList([r], 0, libraryId);
}

async function playNext() {
  const r = await row();
  if (!r) return;
  player.playNext([r]);
  toasts.push({ type: "success", title: $t("track_view.queued_next"), message: r.title });
}

function editTags() {
  if (!track) return;
  popinStore.open($t("tags.edit"), TagEditor, {
    paths: [track.path],
    onsaved: () => {
      toasts.push({ type: "success", title: $t("tags.saved"), message: "" });
      invalidateAll();
    },
  }, { size: "xl", icon: "material-symbols:sell-outline-rounded" });
}

async function copy() {
  if (!track) return;
  try {
    await navigator.clipboard.writeText(filePath(track.path));
    toasts.push({ type: "success", title: chemin.fichier, message: $t("common.copied") });
  } catch {
    // Presse-papiers refusé (page non sécurisée) : le chemin reste sélectionnable à l'écran.
  }
}

// La fiche du menu : celle de l'album, sinon une ligne bâtie sur le détail (mêmes champs utiles).
const ligneMenu = $derived<TrackListRow | null>(courante ?? (track ? ({ ...track, artist_id: null, filename: track.filename, tags: null } as unknown as TrackListRow) : null));

const carteCls = "min-w-0 rounded-2xl border px-5.5 py-5 bg-(--rg-carte) border-(--rg-bd)";
const titreCarte = "mb-4 flex items-center gap-2.5 text-xs font-bold tracking-widest uppercase text-(--rg-mu)";
const ligneDl = "flex justify-between gap-3 py-2.75 min-w-0 border-b border-(--rg-line)";
const lien = "text-(--rg-tx) hover:underline underline-offset-2";
const petitBouton = "h-8 pl-2 pr-2.5 shrink-0 flex items-center gap-1.5 rounded-lg text-[12.5px] font-semibold whitespace-nowrap cursor-pointer transition-colors text-(--rg-tx2) hover:bg-(--rg-s2) hover:text-(--rg-tx)";
</script>

{#if !track}
  <PageState icon="material-symbols:music-note-rounded" message={$t("track_view.error")} lien={{ href: `/library/${libraryId}/tracks`, label: $t("track_view.back") }} />

{:else}
<DetailPage bind:defilement image={pochette} retourHref={`/library/${libraryId}/tracks`} retourLabel={$t("track_view.back")}
            playLabel={$t("track_view.play")} onplay={play}>
  {#snippet mini()}
    <span class="w-8.5 h-8.5 shrink-0 rounded-[7px] overflow-hidden bg-(--rg-s2)">
      {#if pochette}<CoverImg path={pochette} alt="" class="w-full h-full" />{/if}
    </span>
    <b class="truncate text-[15px] text-(--rg-tx)">{track?.title}</b>
    <span class="shrink-0 text-[13px] text-(--rg-mu) max-sm:hidden">{track?.artist ?? ""}</span>
  {/snippet}
  {#snippet barre()}
    <div class="flex gap-0.5">
      {#each [{ id: precedent, i: "material-symbols:chevron-left-rounded", l: "track_view.prev" }, { id: suivant, i: "material-symbols:chevron-right-rounded", l: "track_view.next" }] as o (o.l)}
        <button type="button" disabled={!o.id} title={$t(o.l)} aria-label={$t(o.l)}
                class="w-8 h-8 flex items-center justify-center rounded-lg cursor-pointer transition-colors text-(--rg-mu) hover:bg-(--rg-s2) hover:text-(--rg-tx) disabled:opacity-30 disabled:cursor-default disabled:hover:bg-transparent"
                onclick={() => o.id && goto(`/library/${libraryId}/tracks/${o.id}`)}>
          <Icon icon={o.i} width="22" />
        </button>
      {/each}
    </div>
  {/snippet}

  <!-- ─── En-tête ─── -->
  <div class="relative flex flex-wrap items-end gap-8 pt-3 pb-7">
    <div class="relative w-58 @max-[760px]:w-45 aspect-square shrink-0 rounded-[14px] overflow-hidden shadow-[0_24px_60px_rgba(0,0,0,0.3)] dark:shadow-[0_24px_60px_rgba(0,0,0,0.55)]">
      {#if pochette}
        <ImgZoom path={pochette} alt={track.title} class="block w-full h-full" hint>
          <CoverImg path={pochette} alt={track.title} size="full" class="w-full h-full" />
        </ImgZoom>
      {:else}
        <div class="w-full h-full flex items-center justify-center text-(--rg-mu2) shadow-[inset_0_0_0_1px_var(--rg-bd)]
                    bg-[repeating-linear-gradient(135deg,var(--rg-s2)_0_10px,var(--rg-carte)_10px_20px)]">
          <Icon icon="material-symbols:music-note-rounded" width="64" />
        </div>
      {/if}
      <span class="absolute inset-0 rounded-[14px] ring-1 ring-inset ring-black/5 dark:ring-white/6 pointer-events-none"></span>
    </div>

    <div class="flex-[1_1_320px] min-w-0 flex flex-col gap-2.5">
      <div class="flex flex-wrap items-center gap-2.5 text-xs font-bold tracking-widest uppercase text-(--rg-tx2)">
        {$t("track_view.kicker")}
        {#if qualite}<QualityBadge palier={qualite.palier} texte={qualite.texte} class="px-2 py-0.75" />{/if}
      </div>

      <h1 class="max-w-[1100px] font-extrabold leading-[1.12] tracking-[-0.03em] text-balance line-clamp-3 text-(--rg-tx)
                 {track.title.length > 40 ? 'text-[44px] @max-[760px]:text-[30px]' : 'text-[56px] @max-[760px]:text-[38px]'}" title={track.title}>{track.title}</h1>

      <div class="flex flex-wrap items-center gap-x-3 gap-y-2 text-[15px] text-(--rg-mu)">
        {#if credits.length}
          <span class="flex flex-wrap items-center gap-x-1">
            {#each credits as c, i (c.artist_id)}
              {#if i > 0}<span class="text-(--rg-mu2)">,</span>{/if}
              {#if c.library_artist_id}
                <a href={`/library/${libraryId}/artists/${c.artist_id}`} class="font-bold {lien}">{c.name}</a>
              {:else}
                <span class="font-bold text-(--rg-tx)">{c.name}</span>
              {/if}
            {/each}
          </span>
        {:else if track.artist}
          {#if artisteId}<a href={`/library/${libraryId}/artists/${artisteId}`} class="font-bold {lien}">{track.artist}</a>{:else}<span class="font-bold text-(--rg-tx)">{track.artist}</span>{/if}
        {/if}
        {#if track.album}
          <span class="text-(--rg-mu2)">·</span>
          {#if track.album_id}<a href={`/library/${libraryId}/albums/${track.album_id}`} class="font-bold {lien}">{track.album}</a>{:else}<span>{track.album}</span>{/if}
        {/if}
        {#if Number(track.year)}
          <span class="text-(--rg-mu2)">·</span>
          <a href={`/library/${libraryId}/albums?annee=${Number(track.year)}`} class="hover:text-(--rg-tx) hover:underline underline-offset-2"
             title={$t("album_view.year_title", { y: Number(track.year) })}>{Number(track.year)}</a>
        {/if}
        {#if track.duration}
          <span class="text-(--rg-mu2)">·</span>
          <span class="tabular-nums">{minutesSeconds(track.duration)}</span>
        {/if}
      </div>

      <div class="flex flex-wrap gap-x-4 gap-y-1.5 text-[13px] text-(--rg-mu)">
        {#if numero}
          <span class="whitespace-nowrap">{$t("track_view.track_label")} <b class="font-semibold text-(--rg-tx2)">{numero}</b>{#if totalPistes}{" "}{$t("track_view.of_total", { total: totalPistes })}{/if}</span>
        {/if}
        <span class="whitespace-nowrap">{ecoute}</span>
        {#if longDate(track.created_at)}
          <span class="whitespace-nowrap">{$t("track_view.added")} <b class="font-semibold text-(--rg-tx2)">{longDate(track.created_at)}</b></span>
        {/if}
      </div>

      <div class="flex flex-wrap items-center gap-2.5 mt-2">
        <PlayButton label={$t("track_view.play")} onclick={play} />
        <RoundButton icon="material-symbols:queue-music-rounded" title={$t("track_view.play_next")} onclick={playNext} />
        <RoundButton icon={aime ? "material-symbols:favorite-rounded" : "material-symbols:favorite-outline-rounded"} pressed={aime}
                     title={$t("tracks_view.like")} onclick={() => track && liked.toggle(track.path)} />
        <div class="h-12 px-3.5 flex items-center rounded-full border border-(--rg-bd2) bg-white/40 dark:bg-black/25" title={$t("track_view.rate")}>
          <StarRating trackId={track.id} value={track.rating} size={22} ton="or" />
        </div>
        <RoundButton icon="material-symbols:more-horiz" title={$t("album_view.more")}
                     onclick={(e) => { const r = (e.currentTarget as HTMLElement).getBoundingClientRect(); menu = { x: r.left, y: r.bottom + 6 }; }} />
      </div>
    </div>
  </div>

  <!-- ─── Audio et tags ; album, artiste et fichier dessous, en 3e colonne en très grand écran (#25) ─── -->
  <div class="grid grid-cols-[minmax(0,1.15fr)_minmax(0,1fr)] gap-5 mt-2 @max-[900px]:grid-cols-1
              @min-[1700px]:grid-cols-[minmax(0,1.15fr)_minmax(0,1fr)_minmax(0,1fr)]">
    <section class={carteCls}>
      <h3 class={titreCarte}>{$t("track_view.audio")}</h3>
      {#if resume}
        <div class="flex items-center gap-4 pt-1 pb-4.5 mb-1.5 border-b border-(--rg-bd)">
          <span class="w-12 h-12 shrink-0 rounded-xl border flex items-center justify-center bg-(--rg-s2) border-(--rg-bd2) text-(--rg-tx2)">
            <Icon icon="material-symbols:graphic-eq-rounded" width="24" />
          </span>
          <div class="min-w-0">
            <b class="block text-[22px] font-extrabold tracking-[-0.01em] text-(--rg-tx)">{resume.titre}</b>
            <small class="block mt-0.75 text-[13px] text-(--rg-mu)">{resume.detail}</small>
          </div>
          <QualityBadge palier={resume.palier} texte={resume.niveau} mono={false} class="ml-auto px-2.5 py-1" />
        </div>
      {/if}
      <dl class="grid grid-cols-2 gap-x-7 @max-[900px]:grid-cols-1">
        {#each audio as x, i (x.l)}
          <div class="{ligneDl} {i >= audio.length - 2 ? '@min-[900px]:border-b-0' : ''} {i === audio.length - 1 ? 'border-b-0' : ''}">
            <dt class="text-[13.5px] whitespace-nowrap text-(--rg-mu)">{$t(x.l)}</dt>
            <dd class="text-sm font-semibold text-right tabular-nums truncate {x.discret ? 'text-(--rg-mu) font-medium' : 'text-(--rg-tx)'}">{x.v}</dd>
          </div>
        {/each}
      </dl>
    </section>

    <section class={carteCls}>
      <h3 class={titreCarte}>
        {$t("track_view.tags")}<span class="flex-1"></span>
        {#if isAdmin}
          <button type="button" class="h-7.5 pl-2 pr-2.5 flex items-center gap-1.5 rounded-lg border text-[12.5px] font-semibold tracking-normal normal-case cursor-pointer transition-colors border-(--rg-bd2) text-(--rg-tx2) hover:bg-(--rg-s2) hover:text-(--rg-tx) disabled:opacity-50 disabled:pointer-events-none"
                  disabled={isCueTrack(track.path)} onclick={editTags}>
            <Icon icon="material-symbols:edit-outline-rounded" width="16" />{$t("track_view.edit")}
          </button>
        {/if}
      </h3>
      <dl class="[&>div:last-child]:border-b-0">
        {#snippet ligne(libelle: string)}
          <dt class="text-[13.5px] whitespace-nowrap text-(--rg-mu)">{libelle}</dt>
        {/snippet}
        <div class={ligneDl}>
          {@render ligne($t("track_view.album_artist"))}
          <dd class="text-sm font-semibold text-right truncate text-(--rg-tx)">
            {#if track.album_artist && album?.artist_id}<a href={`/library/${libraryId}/artists/${album.artist_id}`} class={lien}>{track.album_artist}</a>{:else}{track.album_artist ?? "—"}{/if}
          </dd>
        </div>
        <div class={ligneDl}>
          {@render ligne($t("track_view.genre"))}
          <dd class="text-sm font-semibold text-right truncate text-(--rg-tx)">
            {#if track.genre}<a href={`/library/${libraryId}/genres/${encodeURIComponent(track.genre)}`} class={lien}>{track.genre}</a>{:else}—{/if}
          </dd>
        </div>
        <div class={ligneDl}>
          {@render ligne($t("track_view.year"))}
          <dd class="text-sm font-semibold text-right tabular-nums text-(--rg-tx)">{track.year || "—"}</dd>
        </div>
        <div class={ligneDl}>
          {@render ligne($t("track_view.track"))}
          <dd class="text-sm font-semibold text-right tabular-nums text-(--rg-tx)">{track.track_number ?? "—"}{#if tags.totalPistes}<span class="font-medium text-(--rg-mu)">{" / "}{tags.totalPistes}</span>{/if}</dd>
        </div>
        <div class={ligneDl}>
          {@render ligne($t("track_view.disc"))}
          <dd class="text-sm font-semibold text-right tabular-nums text-(--rg-tx)">{track.disc_number || 1}{#if tags.totalDisques}<span class="font-medium text-(--rg-mu)">{" / "}{tags.totalDisques}</span>{/if}</dd>
        </div>
        {#if tags.compositeur}
          <div class={ligneDl}>
            {@render ligne($t("track_view.composer"))}
            <dd class="text-sm font-semibold text-right truncate text-(--rg-tx)" title={tags.compositeur}><ComposerLinks {libraryId} raw={tags.compositeur} class={lien} /></dd>
          </div>
        {/if}
        {#if tags.label}
          <div class={ligneDl}>
            {@render ligne($t("album_view.label"))}
            <dd class="text-sm font-semibold text-right truncate text-(--rg-tx)" title={tags.label}>{tags.label}</dd>
          </div>
        {/if}
      </dl>
    </section>

    <div class="col-span-2 @max-[900px]:col-span-1 @min-[1700px]:col-span-1 min-w-0 flex flex-col gap-5">
      <!-- ─── Album et artiste ─── -->
      {#if track.album_id || artisteId}
        <div class="grid grid-cols-2 gap-5 @max-[900px]:grid-cols-1 @min-[1700px]:grid-cols-1">
          {#if track.album_id}
            {@const n = album?.total_tracks ?? ordreAlbum.length}
            <a href={`/library/${libraryId}/albums/${track.album_id}`}
               class="group flex items-center gap-4 min-w-0 py-3.5 pl-3.5 pr-4 rounded-2xl border transition-colors bg-(--rg-carte) border-(--rg-bd) hover:border-(--rg-bd2) hover:bg-(--rg-hover)">
              <span class="w-16 h-16 shrink-0 rounded-[10px] overflow-hidden bg-(--rg-s2)">
                {#if album?.cover_url ?? track.thumbnail_path}<CoverImg path={album?.cover_url ?? track.thumbnail_path} alt="" class="w-full h-full" />{/if}
              </span>
              <span class="flex-1 min-w-0">
                <small class="block text-[11px] font-bold tracking-widest uppercase text-(--rg-mu)">{$t("track_view.album")}</small>
                <b class="block mt-0.75 truncate text-[17px] font-bold text-(--rg-tx)">{track.album ?? album?.title}</b>
                <span class="block mt-0.5 text-[13px] text-(--rg-mu)">
                  {[album?.year, `${formatNumber(n)} ${$tc(n, "library_head.tracks_one", "library_head.tracks_n")}`, album?.total_duration ? listenDuration(album.total_duration, $t) : null].filter(Boolean).join(" · ")}
                </span>
              </span>
              <Icon icon="material-symbols:chevron-right-rounded" width="22" class="shrink-0 text-(--rg-mu2) group-hover:text-(--rg-tx)" />
            </a>
          {/if}
          {#if artisteId}
            <a href={`/library/${libraryId}/artists/${artisteId}`}
               class="group flex items-center gap-4 min-w-0 py-3.5 pl-3.5 pr-4 rounded-2xl border transition-colors bg-(--rg-carte) border-(--rg-bd) hover:border-(--rg-bd2) hover:bg-(--rg-hover)">
              <span class="w-16 h-16 shrink-0 rounded-full overflow-hidden flex items-center justify-center bg-(--rg-s2) text-(--rg-mu)">
                {#if portrait}<CoverImg path={portrait} alt="" class="w-full h-full" />{:else}<Icon icon="material-symbols:person-rounded" width="30" />{/if}
              </span>
              <span class="flex-1 min-w-0">
                <small class="block text-[11px] font-bold tracking-widest uppercase text-(--rg-mu)">{$t("artist_view.kicker")}</small>
                <b class="block mt-0.75 truncate text-[17px] font-bold text-(--rg-tx)">{artiste?.name ?? track.artist}</b>
                {#if artiste}
                  <span class="block mt-0.5 text-[13px] text-(--rg-mu)">
                    {formatNumber(artiste.total_albums)} {$tc(artiste.total_albums, "library_head.albums_one", "library_head.albums_n")} · {formatNumber(artiste.total_tracks)} {$tc(artiste.total_tracks, "library_head.tracks_one", "library_head.tracks_n")}
                  </span>
                {/if}
              </span>
              <Icon icon="material-symbols:chevron-right-rounded" width="22" class="shrink-0 text-(--rg-mu2) group-hover:text-(--rg-tx)" />
            </a>
          {/if}
        </div>
      {/if}

      <!-- ─── Fichier ─── -->
      <section class={carteCls}>
        <h3 class={titreCarte}>{$t("track_view.file")}</h3>
        <div class="flex items-center gap-2.5 py-3 pl-4 pr-3 rounded-xl border bg-(--c-fond) dark:bg-zinc-950 border-(--rg-bd)">
          <span class="flex-1 min-w-0 font-mono text-[12.5px] text-(--rg-mu) wrap-anywhere">{chemin.dossier}<span class="text-(--rg-tx)">{chemin.fichier}</span></span>
          <button type="button" class={petitBouton} onclick={copy}>
            <Icon icon="material-symbols:content-copy-outline-rounded" width="17" />{$t("track_view.copy")}
          </button>
        </div>
        <div class="flex flex-wrap items-center gap-x-4.5 gap-y-1.5 mt-3 text-[13px] text-(--rg-mu)">
          {#if longDate(track.created_at)}<span>{$t("track_view.added")} <b class="font-semibold text-(--rg-tx2)">{longDate(track.created_at)}</b></span>{/if}
          {#if longDate(track.last_scanned_at)}<span>{$t("track_view.scanned")} <b class="font-semibold text-(--rg-tx2)">{longDate(track.last_scanned_at)}</b></span>{/if}
          <span class="flex-1"></span>
          {#if lienDossier}
            <!-- Sur le web, « Afficher dans l'explorateur » ouvre le dossier dans l'explorateur de la bibliothèque. -->
            <a href={lienDossier} class={petitBouton}>
              <Icon icon="material-symbols:folder-outline-rounded" width="17" />{$t("track_view.reveal")}
            </a>
          {/if}
        </div>
      </section>
    </div>
  </div>

  <!-- ─── Sur le même album ─── -->
  {#if ordreAlbum.length > 1}
    <section class="mt-12">
      <div class="flex flex-wrap items-end gap-3 mb-4">
        <div class="flex flex-col gap-1 min-w-0">
          <h2 class="text-[22px] font-extrabold tracking-[-0.01em] text-(--rg-tx)">{$t("track_view.same_album")}</h2>
          <span class="text-[13px] text-(--rg-mu)">{track.album} · {formatNumber(ordreAlbum.length)} {$tc(ordreAlbum.length, "library_head.tracks_one", "library_head.tracks_n")}</span>
        </div>
        <span class="flex-1"></span>
        <a href={`/library/${libraryId}/albums/${track.album_id}`}
           class="h-8.5 pl-3 pr-2 flex items-center gap-0.5 rounded-[9px] text-sm font-semibold transition-colors text-(--rg-mu) hover:bg-(--rg-s2) hover:text-(--rg-tx)">
          {$t("track_view.see_album")}<Icon icon="material-symbols:chevron-right-rounded" width="20" />
        </a>
      </div>
      <TrackColumns items={ordreAlbum} key={(x) => x.id}>
        {#snippet row(x, i)}
          <AlbumTrackRow {libraryId} track={x} tracks={ordreAlbum} jaquette={false} artisteAlbum={album?.artist ?? track.album_artist}
                         position={i + 1} marque={x.id === track.id} sousTitre={x.id === track.id ? $t("track_view.this_track") : null} />
        {/snippet}
      </TrackColumns>
    </section>
  {/if}
</DetailPage>

{#if menu && ligneMenu}
  <TrackContextMenu track={ligneMenu} x={menu.x} y={menu.y} {libraryId} showNavigation={true} onclose={() => (menu = null)} />
{/if}
{/if}
