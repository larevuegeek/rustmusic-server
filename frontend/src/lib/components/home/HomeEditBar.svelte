<script lang="ts">
  // Barre du mode « Personnaliser » de l'accueil, comme RustMusic 0.5.3 (HomeEditBar) :
  // dispositions toutes faites, blocs masqués, annuler / rétablir, par défaut, terminé.
  import Icon from "@iconify/svelte";
  import { t } from "$lib/i18n/i18n";
  import type { HomeWidget } from "$lib/config/homeWidgets";

  type PresetView = { key: string; label: string; preview: number[][]; active: boolean };

  let {
    presets,
    hidden,
    canUndo,
    canRedo,
    onpreset,
    onshow,
    onundo,
    onredo,
    onreset,
    ondone,
  }: {
    presets: PresetView[];
    hidden: { key: HomeWidget; label: string }[];
    canUndo: boolean;
    canRedo: boolean;
    onpreset: (key: string) => void;
    onshow: (key: HomeWidget) => void;
    onundo: () => void;
    onredo: () => void;
    onreset: () => void;
    ondone: () => void;
  } = $props();

  const rond = `w-10 h-10 flex items-center justify-center rounded-full cursor-pointer transition-colors
                bg-(--rg-s2) text-(--rg-tx) hover:bg-(--rg-bd) disabled:opacity-30 disabled:cursor-default`;
</script>

<div class="flex flex-wrap items-center gap-x-6 gap-y-3.5 p-4 rounded-[20px] border
            bg-(--rg-carte) border-(--rg-bd) shadow-[0_18px_50px_rgba(0,0,0,0.10)] dark:shadow-[0_18px_50px_rgba(0,0,0,0.55)]">
  <div class="flex flex-col gap-0.5 min-w-0 max-w-72">
    <p class="text-[15px] font-bold text-(--rg-tx)">{$t("home.customize_title")}</p>
    <p class="text-[12.5px] leading-snug text-(--rg-mu)">{$t("home.customize_help")}</p>
  </div>

  <div class="flex flex-col gap-1.5">
    <p class="text-[11px] font-bold text-(--rg-mu)">{$t("home.layouts")}</p>
    <div class="flex gap-2">
      {#each presets as p (p.key)}
        <button type="button" aria-pressed={p.active} onclick={() => onpreset(p.key)}
                class="w-23 p-1.5 rounded-xl border-2 cursor-pointer transition-colors bg-(--rg-creux)
                       {p.active ? 'border-accent-500' : 'border-(--rg-bd) hover:border-accent-500/60'}">
          <span class="flex flex-col gap-[3px] mb-1.5">
            {#each p.preview as row, i (i)}
              <span class="grid grid-cols-4 gap-[3px]">
                {#each row as n, j (j)}
                  <span class="rounded-[2px] {i === 0 ? 'h-3.5 bg-[#c48a2a]/60' : 'h-[7px] bg-(--rg-bd2)'}" style="grid-column: span {n} / span {n};"></span>
                {/each}
              </span>
            {/each}
          </span>
          <span class="block text-[11px] font-semibold text-(--rg-tx) truncate">{$t(p.label)}</span>
        </button>
      {/each}
    </div>
  </div>

  <div class="flex flex-col gap-1.5 min-w-0 max-w-90">
    <p class="text-[11px] font-bold text-(--rg-mu)">{$t("home.hidden_blocks")}</p>
    <div class="flex flex-wrap gap-1.5">
      {#each hidden as h (h.key)}
        <button type="button" title={$t("home.widget_show")} onclick={() => onshow(h.key)}
                class="h-7 flex items-center gap-1 pl-1.5 pr-2.5 rounded-full border text-[12px] font-semibold cursor-pointer transition-colors
                       border-(--rg-bd2) text-(--rg-tx2) hover:border-accent-500 hover:text-accent-600 dark:hover:text-accent-400">
          <Icon icon="material-symbols:add-rounded" width="15" />
          <span>{h.label}</span>
        </button>
      {:else}
        <p class="h-7 flex items-center text-[12.5px] text-(--rg-mu)">{$t("home.no_hidden_block")}</p>
      {/each}
    </div>
  </div>

  <div class="flex-1"></div>

  <div class="flex items-center gap-1.5">
    <button type="button" class={rond} disabled={!canUndo} title={$t("home.undo")} aria-label={$t("home.undo")} onclick={onundo}>
      <Icon icon="material-symbols:undo-rounded" width="19" />
    </button>
    <button type="button" class={rond} disabled={!canRedo} title={$t("home.redo")} aria-label={$t("home.redo")} onclick={onredo}>
      <Icon icon="material-symbols:redo-rounded" width="19" />
    </button>
    <button type="button" onclick={onreset}
            class="h-10 px-4 rounded-full text-sm font-semibold cursor-pointer whitespace-nowrap transition-colors bg-(--rg-s2) text-(--rg-tx) hover:bg-(--rg-bd)">
      {$t("home.layout_default")}
    </button>
    <button type="button" onclick={ondone}
            class="h-10 px-4 rounded-full text-sm font-bold flex items-center gap-2 cursor-pointer whitespace-nowrap bg-(--rg-g) text-(--rg-on-g) hover:brightness-110 transition">
      <Icon icon="material-symbols:check-rounded" width="18" />
      {$t("home.customize_done")}
    </button>
  </div>
</div>
