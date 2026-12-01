<script lang="ts">
  // Statistiques de la bibliothèque, au design de la 0.4 (sa page /stats) : chiffres
  // clés, répartition des formats et de la qualité en anneaux, genres et artistes en
  // barres, morceaux les plus écoutés avec leur pochette.
  import Icon from "@iconify/svelte";
  import { t, lang } from "$lib/i18n/i18n";
  import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
  import { formatBitrate } from "$lib/utils/audioFormat";
  import { formatSize } from "$lib/utils/format";
  import { listenDuration } from "$lib/utils/date";

  let { data } = $props();
  const stats = $derived(data.stats);

  const tr = (key: string) => $t(key);
  const n = (v: number) => v.toLocaleString($lang);

  // Couleurs des anneaux : celles de la 0.4 ; la qualité reprend les teintes des badges.
  const formatColors = ["#22c55e", "#3b82f6", "#a855f7", "#f97316", "#ef4444", "#eab308", "#06b6d4", "#ec4899"];
  const qualite = $derived(stats ? [
    { cle: "stats.quality_hires", valeur: stats.quality_hires, couleur: "#e8a93a" },
    { cle: "stats.quality_lossless", valeur: stats.quality_lossless, couleur: "#22c55e" },
    { cle: "stats.quality_lossy", valeur: stats.quality_lossy, couleur: "#8b948f" },
  ] : []);
  const qualityTotal = $derived(qualite.reduce((s, q) => s + q.valeur, 0));
  const formatsTotal = $derived(stats?.formats.reduce((s, f) => s + f.count, 0) ?? 0);
  // À deux heures par jour, combien de jours pour tout écouter (0.4).
  const jours = $derived(stats ? Math.ceil(stats.total_duration_sec / 7200) : 0);

  const CIRC = 251.3;
  const carte = "p-5 rounded-2xl border bg-(--rg-carte) border-(--rg-bd)";
  const surtitre = "text-[11px] font-bold uppercase tracking-widest text-(--rg-mu)";
</script>

<div class="h-full overflow-y-auto scrollbar-app pl-4 md:pl-8 pr-4 md:pr-14 pt-3 pb-16">
  {#if stats}
    <div class="flex flex-col gap-6">
      <!-- ═══ Chiffres clés ═══ -->
      <div class="grid grid-cols-2 lg:grid-cols-4 gap-4">
        {#each [
          { icon: "material-symbols:music-note-rounded", cle: "stats.tracks", valeur: n(stats.total_tracks) },
          { icon: "material-symbols:album-outline-rounded", cle: "stats.albums", valeur: n(stats.total_albums) },
          { icon: "material-symbols:mic-external-on-outline-rounded", cle: "stats.artists", valeur: n(stats.total_artists) },
          { icon: "material-symbols:schedule-outline-rounded", cle: "stats.total_duration", valeur: listenDuration(stats.total_duration_sec, tr) },
        ] as c (c.cle)}
          <div class={carte}>
            <div class="flex items-center gap-2 mb-3 text-(--rg-mu)">
              <span class="w-8 h-8 rounded-[9px] border flex items-center justify-center bg-(--rg-gbg) border-(--rg-gbd) text-(--rg-g)"><Icon icon={c.icon} width="18" /></span>
              <span class={surtitre}>{$t(c.cle)}</span>
            </div>
            <p class="text-[30px] font-extrabold tracking-[-0.02em] tabular-nums text-(--rg-tx)">{c.valeur}</p>
          </div>
        {/each}
      </div>

      <div class="grid grid-cols-2 lg:grid-cols-4 gap-4">
        {#each [
          { cle: "stats.genres", valeur: n(stats.total_genres) },
          { cle: "stats.size", valeur: formatSize(stats.total_size_bytes) },
          { cle: "stats.avg_bitrate", valeur: formatBitrate(stats.avg_bitrate) },
          { cle: "stats.plays", valeur: n(stats.total_play_count) },
        ] as c (c.cle)}
          <div class="p-4 rounded-2xl border bg-(--rg-carte) border-(--rg-bd)">
            <span class={surtitre}>{$t(c.cle)}</span>
            <p class="mt-1 font-mono text-[22px] font-bold tabular-nums text-(--rg-tx)">{c.valeur}</p>
          </div>
        {/each}
      </div>

      {#if stats.total_duration_sec > 0}
        <p class="flex items-center gap-2 px-4 py-3 rounded-xl border border-(--rg-gbd) bg-(--rg-gbg) text-[13.5px] text-(--rg-tx2)">
          <Icon icon="material-symbols:headphones-outline-rounded" width="19" class="shrink-0 text-(--rg-g)" />
          {$t("stats.listen_plan", { n: n(jours) })}
        </p>
      {/if}

      <!-- ═══ Formats et qualité ═══ -->
      <div class="grid grid-cols-1 lg:grid-cols-2 gap-6">
        <div class="{carte} p-6!">
          <h3 class="{surtitre} mb-1">{$t("stats.audio_formats")}</h3>
          <p class="text-[12.5px] text-(--rg-mu2) mb-5">{$t("stats.formats_hint")}</p>
          <div class="flex items-center gap-8">
            <svg viewBox="0 0 100 100" class="w-32 h-32 shrink-0 -rotate-90" aria-hidden="true">
              <circle cx="50" cy="50" r="40" fill="none" stroke="var(--rg-s2)" stroke-width="12" />
              {#each stats.formats as fmt, i (fmt.name)}
                {@const offset = stats.formats.slice(0, i).reduce((s, f) => s + f.count, 0)}
                <circle cx="50" cy="50" r="40" fill="none" stroke={formatColors[i % formatColors.length]} stroke-width="12"
                        stroke-dasharray="{(fmt.count / Math.max(1, formatsTotal)) * CIRC} {CIRC}"
                        stroke-dashoffset={-(offset / Math.max(1, formatsTotal)) * CIRC} class="transition-all duration-500" />
              {/each}
            </svg>
            <div class="flex flex-col gap-2 min-w-0 flex-1">
              {#each stats.formats.slice(0, 6) as fmt, i (fmt.name)}
                <div class="flex items-center gap-2">
                  <span class="w-2.5 h-2.5 rounded-full shrink-0" style="background: {formatColors[i % formatColors.length]};"></span>
                  <span class="text-[13px] text-(--rg-tx2) truncate">{fmt.name}</span>
                  <span class="ml-auto font-mono text-[11px] tabular-nums text-(--rg-mu)">{Math.round((fmt.count / Math.max(1, formatsTotal)) * 100)}%</span>
                </div>
              {/each}
            </div>
          </div>
        </div>

        <div class="{carte} p-6!">
          <h3 class="{surtitre} mb-1">{$t("stats.audio_quality")}</h3>
          <p class="text-[12.5px] text-(--rg-mu2) mb-5">{$t("stats.quality_hint")}</p>
          <div class="flex items-center gap-8">
            <svg viewBox="0 0 100 100" class="w-32 h-32 shrink-0 -rotate-90" aria-hidden="true">
              <circle cx="50" cy="50" r="40" fill="none" stroke="var(--rg-s2)" stroke-width="12" />
              {#if qualityTotal > 0}
                {#each qualite as q, i (q.cle)}
                  {@const avant = qualite.slice(0, i).reduce((s, x) => s + x.valeur, 0)}
                  <circle cx="50" cy="50" r="40" fill="none" stroke={q.couleur} stroke-width="12"
                          stroke-dasharray="{(q.valeur / qualityTotal) * CIRC} {CIRC}" stroke-dashoffset={-(avant / qualityTotal) * CIRC} />
                {/each}
              {/if}
            </svg>
            <div class="flex flex-col gap-3">
              {#each qualite as q (q.cle)}
                <div class="flex items-center gap-2">
                  <span class="w-2.5 h-2.5 rounded-full" style="background: {q.couleur};"></span>
                  <span class="text-[13px] text-(--rg-tx2)">{$t(q.cle)}</span>
                  <span class="ml-2 font-mono text-[11px] tabular-nums text-(--rg-mu)">{n(q.valeur)}</span>
                </div>
              {/each}
            </div>
          </div>
        </div>
      </div>

      <!-- ═══ Genres et artistes ═══ -->
      <div class="grid grid-cols-1 lg:grid-cols-2 gap-6">
        {#each [
          { cle: "stats.top_genres", liste: stats.top_genres, artistes: false },
          { cle: "stats.top_artists", liste: stats.top_artists, artistes: true },
        ] as bloc (bloc.cle)}
          <div class="{carte} p-6!">
            <h3 class="{surtitre} mb-5">{$t(bloc.cle)}</h3>
            <div class="flex flex-col gap-2.5">
              {#each bloc.liste as item, i (item.name)}
                {@const max = bloc.liste[0]?.count ?? 1}
                <div class="flex items-center gap-3">
                  <span class="w-4 text-right font-mono text-[11px] tabular-nums text-(--rg-mu2)">{i + 1}</span>
                  <div class="flex-1 min-w-0">
                    <div class="flex items-center justify-between mb-1">
                      <span class="text-[13px] font-semibold text-(--rg-tx) truncate">{item.name}</span>
                      <span class="ml-2 shrink-0 text-[11px] tabular-nums text-(--rg-mu)">
                        {bloc.artistes ? (item.count === 1 ? $t("home.track_one") : $t("home.tracks_n", { n: item.count })) : n(item.count)}
                      </span>
                    </div>
                    <div class="h-1.5 rounded-full overflow-hidden bg-(--rg-s2)">
                      <div class="h-full rounded-full bg-(--rg-g) transition-all duration-500" style="width: {(item.count / Math.max(1, max)) * 100}%"></div>
                    </div>
                  </div>
                </div>
              {/each}
            </div>
          </div>
        {/each}
      </div>

      <!-- ═══ Les plus écoutés ═══ -->
      <div class="{carte} p-6!">
        <h3 class="{surtitre} mb-1">{$t("stats.most_played")}</h3>
        <p class="text-[12.5px] text-(--rg-mu2) mb-4">{$t("stats.most_played_hint")}</p>
        {#if stats.top_played.length === 0}
          <p class="py-6 text-center text-[13px] text-(--rg-mu)">{$t("ui.aucune_ecoute_pour_l_instant")}</p>
        {:else}
          <div class="flex flex-col gap-1">
            {#each stats.top_played as track, i (i)}
              {@const max = stats.top_played[0]?.play_count ?? 1}
              <!-- La vignette est servie par le serveur, hors du type partagé. -->
              {@const vignette = (track as { thumbnail_path?: string | null }).thumbnail_path ?? null}
              <div class="flex items-center gap-3 p-2 rounded-xl transition-colors hover:bg-(--rg-s2)">
                <span class="w-5 text-right font-mono text-[11px] tabular-nums text-(--rg-mu2)">{i + 1}</span>
                {#if vignette}
                  <CoverImg path={vignette} alt="" class="w-9 h-9 rounded-md shrink-0" />
                {:else}
                  <span class="w-9 h-9 rounded-md shrink-0 flex items-center justify-center bg-(--rg-s2) text-(--rg-mu2)"><Icon icon="material-symbols:music-note-rounded" width="16" /></span>
                {/if}
                <div class="flex-1 min-w-0">
                  <div class="flex items-center justify-between">
                    <div class="min-w-0 mr-3">
                      <p class="text-sm font-semibold text-(--rg-tx) truncate" title={track.title}>{track.title}</p>
                      <p class="text-[12px] text-(--rg-mu) truncate">{track.artist ?? ""}</p>
                    </div>
                    <span class="shrink-0 text-xs tabular-nums text-(--rg-mu)">{$t(track.play_count > 1 ? "stats.plays_n" : "stats.plays_one", { n: track.play_count })}</span>
                  </div>
                  <div class="h-1 mt-1.5 rounded-full overflow-hidden bg-(--rg-s2)">
                    <div class="h-full rounded-full bg-(--rg-g) transition-all duration-500" style="width: {(track.play_count / Math.max(1, max)) * 100}%"></div>
                  </div>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    </div>
  {:else}
    <div class="flex flex-col items-center justify-center gap-3 py-20 text-(--rg-mu)">
      <Icon icon="material-symbols:monitoring-rounded" width="34" />
      <p class="text-sm">{$t("ui.statistiques_indisponibles")}</p>
    </div>
  {/if}
</div>
