<script module lang="ts">
  export type Severity = "essential" | "incomplete" | "coherence" | "duplicate" | "blocked";
  export type AuditGroup = { kind: string; severity: Severity; count: number; paths: string[]; samples: string[] };
</script>

<script lang="ts">
  // Ce qu'il y a à corriger dans la bibliothèque (0.4) : l'écran d'accueil de l'atelier
  // ouvert sans morceaux. Il dit ce qui cloche, et un clic verse les fichiers concernés
  // dans l'atelier. Rangé par ce qui empêche (sans titre) avant ce qui manque (sans année).
  // Lu par GET /api/libraries/{id}/audit.
  import Icon from "@iconify/svelte";
  import { fade } from "svelte/transition";
  import { t } from "$lib/i18n/i18n";
  import { sendJson } from "$lib/api/json";

  type AuditReport = { scanned: number; groups: AuditGroup[] };

  const SEVERITY_ORDER: Severity[] = ["essential", "coherence", "duplicate", "incomplete", "blocked"];

  const { libraryId, onpick }: {
    libraryId: number;
    /** Verse une catégorie dans l'atelier. */
    onpick: (group: AuditGroup, label: string) => void;
  } = $props();

  let report = $state<AuditReport | null>(null);
  let loading = $state(false);
  let error = $state<string | null>(null);

  // La bibliothèque change quand on passe de l'une à l'autre sans quitter l'atelier.
  $effect(() => {
    run(libraryId);
  });

  async function run(id: number) {
    loading = true;
    error = null;
    const { result, error: failure } = await sendJson<AuditReport>(`/api/libraries/${id}/audit`);
    loading = false;
    if (!result?.valid || !result.data) {
      error = failure ?? Object.values(result?.errors ?? {})[0] ?? null;
      return;
    }
    report = result.data;
  }

  const sections = $derived(
    SEVERITY_ORDER.map((severity) => ({ severity, groups: (report?.groups ?? []).filter((g) => g.severity === severity) })).filter((s) => s.groups.length > 0),
  );
  // Un même fichier compte dans plusieurs catégories : on compte les fichiers distincts.
  const total = $derived(new Set((report?.groups ?? []).flatMap((g) => g.paths)).size);

  const ACCENT: Record<Severity, string> = {
    essential: "text-red-500",
    coherence: "text-amber-600 dark:text-amber-400",
    duplicate: "text-violet-500 dark:text-violet-400",
    incomplete: "text-sky-600 dark:text-sky-400",
    blocked: "text-(--rg-mu2)",
  };
  const ICON: Record<Severity, string> = {
    essential: "lucide:circle-alert",
    coherence: "lucide:git-compare-arrows",
    duplicate: "lucide:copy",
    incomplete: "lucide:circle-dashed",
    blocked: "lucide:lock",
  };
</script>

<div class="flex-1 min-h-0 overflow-y-auto scrollbar-app">
  <div class="max-w-4xl mx-auto px-6 py-8">
    <div class="flex items-start gap-3 mb-6">
      <span class="w-11 h-11 shrink-0 rounded-xl border flex items-center justify-center bg-(--rg-gbg) border-(--rg-gbd) text-(--rg-g)">
        <Icon icon="material-symbols:table-edit-outline-rounded" width="22" />
      </span>
      <div class="min-w-0 flex-1">
        <h2 class="text-[20px] font-extrabold tracking-[-0.01em] text-(--rg-tx)">{$t("audit.title")}</h2>
        <p class="mt-0.5 text-[13px] text-(--rg-mu)">
          {#if loading}
            {$t("audit.scanning")}
          {:else if report}
            <!-- Le dénominateur compte autant que le numérateur. -->
            <span class="font-mono">{total} / {report.scanned}</span> {$t("audit.tracks_concerned")}
          {/if}
        </p>
      </div>
      <button type="button" onclick={() => run(libraryId)} disabled={loading}
              class="shrink-0 h-8.5 px-3 flex items-center gap-1.5 rounded-[10px] border text-[13px] font-semibold cursor-pointer transition-colors disabled:opacity-40
                     bg-(--rg-carte) border-(--rg-bd) text-(--rg-tx2) hover:border-(--rg-bd2) hover:text-(--rg-tx)">
        <Icon icon="material-symbols:refresh-rounded" width="17" class={loading ? "animate-spin" : ""} />
        {$t("audit.rescan")}
      </button>
    </div>

    {#if error}
      <p class="flex items-start gap-2 px-3 py-2.5 rounded-xl text-[13px] bg-red-500/10 text-red-500" transition:fade={{ duration: 120 }}>
        <Icon icon="material-symbols:error-outline-rounded" width="17" class="shrink-0" />
        <span class="min-w-0">{error}</span>
      </p>
    {:else if loading && !report}
      <!-- Le squelette reprend la forme des lignes : la mise en page ne bouge pas à l'arrivée des constats. -->
      <div class="space-y-2" aria-hidden="true">
        {#each Array.from({ length: 5 }) as _, i (i)}
          <div class="h-15 rounded-xl animate-pulse bg-(--rg-carte)"></div>
        {/each}
      </div>
    {:else if report && sections.length === 0}
      <div class="flex flex-col items-center justify-center gap-3 py-20 text-center">
        <Icon icon="material-symbols:check-circle-outline-rounded" width="36" class="text-(--rg-g)" />
        <p class="text-[15px] font-semibold text-(--rg-tx)">{$t("audit.all_good")}</p>
        <p class="max-w-sm text-[13px] leading-relaxed text-(--rg-mu)">{$t("audit.all_good_hint")}</p>
      </div>
    {:else}
      <div class="space-y-7">
        {#each sections as section (section.severity)}
          <div>
            <div class="flex items-center gap-2 mb-2 px-1">
              <Icon icon={ICON[section.severity]} width="14" class="shrink-0 {ACCENT[section.severity]}" />
              <span class="text-[11px] font-bold uppercase tracking-widest {ACCENT[section.severity]}">{$t(`audit.severity.${section.severity}`)}</span>
              <span class="flex-1 h-px bg-(--rg-bd)"></span>
            </div>
            <div class="space-y-1.5">
              {#each section.groups as group (group.kind)}
                {@const label = $t(`audit.kind.${group.kind}`)}
                <button type="button" onclick={() => onpick(group, label)}
                        class="group w-full flex items-center gap-3 px-3.5 py-3 rounded-xl border text-left cursor-pointer transition-colors
                               bg-(--rg-carte) border-(--rg-bd) hover:border-(--rg-bd2)">
                  <span class="min-w-0 flex-1">
                    <span class="block text-[14px] font-semibold text-(--rg-tx)">{label}</span>
                    <!-- Les exemples disent si le constat concerne ce qu'on croit. -->
                    <span class="block mt-0.5 text-[12px] truncate text-(--rg-mu)">
                      {group.samples.join(" · ")}{#if group.count > group.samples.length}…{/if}
                    </span>
                  </span>
                  <span class="shrink-0 px-2 py-0.5 rounded-md font-mono text-[11px] font-bold tabular-nums bg-(--rg-s2) text-(--rg-tx2)">{group.count}</span>
                  <Icon icon="material-symbols:arrow-forward-rounded" width="17" class="shrink-0 text-(--rg-mu2) transition-transform group-hover:translate-x-0.5 group-hover:text-(--rg-tx2)" />
                </button>
              {/each}
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>
