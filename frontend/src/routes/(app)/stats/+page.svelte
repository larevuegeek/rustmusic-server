<script lang="ts">
  // Statistiques (reprises de la 0.4) : chiffres clés, formats et qualité en anneaux,
  // genres et artistes en barres, morceaux les plus écoutés. Teinte du profil qui écoute.
  import Icon from "@iconify/svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";

  import { lang, t } from "$lib/i18n/i18n";
  import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
  import { activeProfil } from "$lib/stores/profil/profil.store";
  import type { MeData } from "$lib/types/response/account";
  import type { Library } from "$lib/types/response/library";
  import { formatBitrate } from "$lib/utils/audioFormat";
  import { listenDuration } from "$lib/utils/date";
  import { formatSize } from "$lib/utils/format";

  let { data } = $props();
  const stats = $derived(data.stats);
  const libraries = $derived((page.data.libraries ?? []) as Library[]);

  const me = $derived(page.data.me as MeData | undefined);
  const profil = $derived(me?.profils.find((p) => p.id === $activeProfil) ?? me?.profils[0] ?? null);
  const profilColor = $derived(profil?.color ?? "#22c55e");

  const n = (x: number) => x.toLocaleString($lang);

  // Couleurs des graphiques
  const formatColors = ["#22c55e", "#3b82f6", "#a855f7", "#f97316", "#ef4444", "#eab308", "#06b6d4", "#ec4899"];
  const qualityColors = { hires: "#22c55e", lossless: "#3b82f6", lossy: "#6b7280" };
  const qualityTotal = $derived(stats ? stats.quality_hires + stats.quality_lossless + stats.quality_lossy : 0);
  const formatTotal = $derived(stats?.formats.reduce((s, f) => s + f.count, 0) ?? 0);
  // Périmètre de l'anneau (r = 40) : chaque part en est une fraction.
  const RING = 251.3;

  const carte = "p-5 rounded-2xl bg-neutral-100/60 dark:bg-white/4 border border-neutral-200/50 dark:border-white/6";
</script>

<svelte:head><title>{$t("stats.title")}</title></svelte:head>

<div class="home-maquette py-6 px-4 md:px-10 h-full overflow-y-auto overscroll-contain scrollbar-app">
  <!-- En-tête -->
  <div class="flex flex-wrap items-center gap-3 mb-8">
    <button
      type="button"
      class="w-8 h-8 flex items-center justify-center rounded-lg cursor-pointer
             text-neutral-400 hover:text-neutral-700 dark:hover:text-neutral-200
             hover:bg-neutral-100 dark:hover:bg-neutral-800 transition-all"
      onclick={() => history.back()}
      aria-label={$t("settings.back")}
      title={$t("settings.back")}
    >
      <Icon icon="lucide:arrow-left" width="16" />
    </button>
    <div class="min-w-0">
      <h1 class="text-2xl font-bold tracking-tight text-neutral-900 dark:text-neutral-100">{$t("stats.title")}</h1>
      <div class="mt-1 h-0.5 w-10 rounded-full" style="background: {profilColor};"></div>
    </div>
    <!-- Une bibliothèque à la fois : la 0.4 montrait celle choisie dans la barre latérale. -->
    {#if libraries.length > 1 && data.library}
      <label class="ml-auto flex items-center gap-2 text-xs text-neutral-500">
        <Icon icon="material-symbols:library-music-outline-rounded" width="16" />
        <select
          class="h-8 pl-2.5 pr-8 rounded-lg text-[13px] font-medium cursor-pointer border bg-white dark:bg-neutral-900
                 border-neutral-200 dark:border-white/10 text-neutral-800 dark:text-neutral-200 focus:ring-0"
          value={data.library.id}
          aria-label={$t("nav.library")}
          onchange={(e) => goto(`/stats?library=${e.currentTarget.value}`, { replaceState: true })}
        >
          {#each libraries as l (l.id)}<option value={l.id}>{l.name}</option>{/each}
        </select>
      </label>
    {/if}
  </div>

  {#if !data.library}
    <p class="py-20 text-center text-sm text-neutral-500">{$t("server.stats_no_library")}</p>
  {:else if stats}
    <div class="space-y-8">
      <!-- ═══ Chiffres clés ═══ -->
      <div class="grid grid-cols-2 md:grid-cols-4 gap-4">
        {#each [
          { icon: "lucide:music", label: $t("stats.tracks"), value: n(stats.total_tracks) },
          { icon: "lucide:disc-album", label: $t("stats.albums"), value: n(stats.total_albums) },
          { icon: "lucide:mic-2", label: $t("stats.artists"), value: n(stats.total_artists) },
          { icon: "lucide:clock", label: $t("stats.total_duration"), value: listenDuration(stats.total_duration_sec, $t) },
        ] as c (c.icon)}
          <div class={carte}>
            <div class="flex items-center gap-2 text-neutral-400 mb-3">
              <Icon icon={c.icon} width={14} />
              <span class="text-[10px] uppercase tracking-widest font-medium">{c.label}</span>
            </div>
            <p class="text-3xl font-bold text-neutral-900 dark:text-white tabular-nums">{c.value}</p>
          </div>
        {/each}
      </div>

      <div class="grid grid-cols-2 md:grid-cols-4 gap-4">
        {#each [
          { label: $t("stats.genres"), value: n(stats.total_genres) },
          { label: $t("stats.size"), value: formatSize(stats.total_size_bytes) },
          { label: $t("stats.avg_bitrate"), value: formatBitrate(stats.avg_bitrate) },
          { label: $t("stats.plays"), value: n(stats.total_play_count) },
        ] as c (c.label)}
          <div class="{carte} p-4!">
            <span class="text-[10px] uppercase tracking-widest text-neutral-400 font-medium">{c.label}</span>
            <p class="text-2xl font-bold text-neutral-900 dark:text-white mt-1">{c.value}</p>
          </div>
        {/each}
      </div>

      <!-- ═══ Anneaux ═══ -->
      <div class="grid grid-cols-1 md:grid-cols-2 gap-6">
        <!-- Formats -->
        <div class="{carte} p-6!">
          <h3 class="text-xs font-semibold uppercase tracking-widest text-neutral-400 mb-5">{$t("stats.audio_formats")}</h3>
          <div class="flex items-center gap-8">
            <svg viewBox="0 0 100 100" class="w-32 h-32 shrink-0 -rotate-90" aria-hidden="true">
              {#if formatTotal > 0}
                {#each stats.formats as fmt, i (fmt.name)}
                  {@const offset = stats.formats.slice(0, i).reduce((s, f) => s + f.count, 0)}
                  <circle cx="50" cy="50" r="40" fill="none" stroke={formatColors[i % formatColors.length]} stroke-width="12"
                          stroke-dasharray="{(fmt.count / formatTotal) * RING} {RING}"
                          stroke-dashoffset={-(offset / formatTotal) * RING}
                          class="transition-all duration-500" />
                {/each}
              {/if}
            </svg>
            <div class="flex flex-col gap-2 min-w-0 flex-1">
              {#each stats.formats.slice(0, 6) as fmt, i (fmt.name)}
                <div class="flex items-center gap-2">
                  <div class="w-2.5 h-2.5 rounded-full shrink-0" style="background: {formatColors[i % formatColors.length]};"></div>
                  <span class="text-xs text-neutral-700 dark:text-neutral-300 truncate">{fmt.name}</span>
                  <span class="text-[10px] text-neutral-400 ml-auto tabular-nums">{Math.round((fmt.count / Math.max(1, formatTotal)) * 100)}%</span>
                </div>
              {/each}
            </div>
          </div>
        </div>

        <!-- Qualité -->
        <div class="{carte} p-6!">
          <h3 class="text-xs font-semibold uppercase tracking-widest text-neutral-400 mb-5">{$t("stats.audio_quality")}</h3>
          <div class="flex items-center gap-8">
            <svg viewBox="0 0 100 100" class="w-32 h-32 shrink-0 -rotate-90" aria-hidden="true">
              {#if qualityTotal > 0}
                <circle cx="50" cy="50" r="40" fill="none" stroke={qualityColors.hires} stroke-width="12"
                        stroke-dasharray="{(stats.quality_hires / qualityTotal) * RING} {RING}" stroke-dashoffset="0" />
                <circle cx="50" cy="50" r="40" fill="none" stroke={qualityColors.lossless} stroke-width="12"
                        stroke-dasharray="{(stats.quality_lossless / qualityTotal) * RING} {RING}"
                        stroke-dashoffset={-(stats.quality_hires / qualityTotal) * RING} />
                <circle cx="50" cy="50" r="40" fill="none" stroke={qualityColors.lossy} stroke-width="12"
                        stroke-dasharray="{(stats.quality_lossy / qualityTotal) * RING} {RING}"
                        stroke-dashoffset={-((stats.quality_hires + stats.quality_lossless) / qualityTotal) * RING} />
              {/if}
            </svg>
            <div class="flex flex-col gap-3">
              {#each [
                { color: qualityColors.hires, label: $t("stats.quality_hires"), value: stats.quality_hires },
                { color: qualityColors.lossless, label: $t("stats.quality_lossless"), value: stats.quality_lossless },
                { color: qualityColors.lossy, label: $t("stats.quality_lossy"), value: stats.quality_lossy },
              ] as q (q.color)}
                <div class="flex items-center gap-2">
                  <div class="w-2.5 h-2.5 rounded-full" style="background: {q.color};"></div>
                  <span class="text-xs text-neutral-700 dark:text-neutral-300">{q.label}</span>
                  <span class="text-[10px] text-neutral-400 ml-2 tabular-nums">{n(q.value)}</span>
                </div>
              {/each}
            </div>
          </div>
        </div>
      </div>

      <!-- ═══ Barres ═══ -->
      <div class="grid grid-cols-1 md:grid-cols-2 gap-6">
        <div class="{carte} p-6!">
          <h3 class="text-xs font-semibold uppercase tracking-widest text-neutral-400 mb-5">{$t("stats.top_genres")}</h3>
          <div class="flex flex-col gap-2.5">
            {#each stats.top_genres as genre, i (genre.name)}
              {@const max = stats.top_genres[0]?.count || 1}
              <div class="flex items-center gap-3">
                <span class="text-[10px] text-neutral-400 w-4 text-right tabular-nums">{i + 1}</span>
                <div class="flex-1 min-w-0">
                  <div class="flex items-center justify-between mb-1">
                    <span class="text-xs font-medium text-neutral-700 dark:text-neutral-200 truncate">{genre.name}</span>
                    <span class="text-[10px] text-neutral-400 tabular-nums shrink-0 ml-2">{n(genre.count)}</span>
                  </div>
                  <div class="h-1.5 rounded-full bg-neutral-200/60 dark:bg-white/8 overflow-hidden">
                    <div class="h-full rounded-full transition-all duration-500" style="width: {(genre.count / max) * 100}%; background: {profilColor};"></div>
                  </div>
                </div>
              </div>
            {/each}
          </div>
        </div>

        <div class="{carte} p-6!">
          <h3 class="text-xs font-semibold uppercase tracking-widest text-neutral-400 mb-5">{$t("stats.top_artists")}</h3>
          <div class="flex flex-col gap-2.5">
            {#each stats.top_artists as artist, i (artist.name)}
              {@const max = stats.top_artists[0]?.count || 1}
              <div class="flex items-center gap-3">
                <span class="text-[10px] text-neutral-400 w-4 text-right tabular-nums">{i + 1}</span>
                <div class="flex-1 min-w-0">
                  <div class="flex items-center justify-between mb-1">
                    <span class="text-xs font-medium text-neutral-700 dark:text-neutral-200 truncate">{artist.name}</span>
                    <span class="text-[10px] text-neutral-400 tabular-nums shrink-0 ml-2">{artist.count === 1 ? $t("home.track_one") : $t("home.tracks_n", { n: n(artist.count) })}</span>
                  </div>
                  <div class="h-1.5 rounded-full bg-neutral-200/60 dark:bg-white/8 overflow-hidden">
                    <div class="h-full rounded-full transition-all duration-500" style="width: {(artist.count / max) * 100}%; background: {profilColor};"></div>
                  </div>
                </div>
              </div>
            {/each}
          </div>
        </div>
      </div>

      <!-- ═══ Les plus écoutés ═══ -->
      {#if stats.top_played.length > 0}
        <div class="{carte} p-6!">
          <h3 class="text-xs font-semibold uppercase tracking-widest text-neutral-400 mb-5">{$t("stats.most_played")}</h3>
          <div class="flex flex-col gap-1">
            {#each stats.top_played as track, i (i)}
              {@const max = stats.top_played[0]?.play_count || 1}
              <div class="flex items-center gap-3 p-2 rounded-lg hover:bg-neutral-200/40 dark:hover:bg-white/4 transition-colors">
                <span class="text-[11px] text-neutral-400 w-5 text-right tabular-nums font-medium">{i + 1}</span>
                {#if track.thumbnail_path}
                  <CoverImg path={track.thumbnail_path} alt="" class="w-9 h-9 rounded object-cover shrink-0" />
                {:else}
                  <div class="w-9 h-9 rounded bg-neutral-200 dark:bg-white/8 flex items-center justify-center shrink-0">
                    <Icon icon="lucide:music" width={14} class="text-neutral-400" />
                  </div>
                {/if}
                <div class="flex-1 min-w-0">
                  <div class="flex items-center justify-between">
                    <div class="min-w-0 mr-3">
                      <p class="text-sm font-medium text-neutral-800 dark:text-neutral-100 truncate" title={track.title}>{track.title}</p>
                      <p class="text-[11px] text-neutral-400 truncate">{track.artist ?? ""}</p>
                    </div>
                    <span class="text-xs text-neutral-400 tabular-nums shrink-0">{$t(track.play_count > 1 ? "stats.plays_n" : "stats.plays_one", { n: n(track.play_count) })}</span>
                  </div>
                  <div class="h-1 rounded-full bg-neutral-200/60 dark:bg-white/8 overflow-hidden mt-1.5">
                    <div class="h-full rounded-full transition-all duration-500" style="width: {(track.play_count / max) * 100}%; background: {profilColor};"></div>
                  </div>
                </div>
              </div>
            {/each}
          </div>
        </div>
      {/if}
    </div>
  {:else}
    <p class="py-20 text-center text-sm text-neutral-500">{$t("msg.le_serveur_ne_repond_pas_reessayez_dans")}</p>
  {/if}
</div>
