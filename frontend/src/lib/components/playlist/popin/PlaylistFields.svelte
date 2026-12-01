<script lang="ts">
  // Le corps commun des popins « Nouvelle playlist » et « Modifier » (0.4) : l'aperçu tel qu'il
  // apparaîtra, le nom, la description, puis la couleur et l'icône.
  import Icon from "@iconify/svelte";
  import { t } from "$lib/i18n/i18n";
  import { PLAYLIST_COLORS, PLAYLIST_ICONS } from "../playlistConfig";

  let {
    name = $bindable(""),
    description = $bindable(""),
    colorIndex = $bindable(0),
    iconIndex = $bindable(0),
    apercuNom,
    apercuSous,
    namePlaceholder,
    error = "",
    disabled = false,
    onsubmit,
  }: {
    name?: string;
    description?: string;
    colorIndex?: number;
    iconIndex?: number;
    /** Nom affiché tant que le champ est vide. */
    apercuNom: string;
    /** Taille et nature, sous le nom. */
    apercuSous: string;
    namePlaceholder: string;
    /** Message déjà traduit. */
    error?: string;
    disabled?: boolean;
    /** Entrée dans le champ du nom. */
    onsubmit: () => void;
  } = $props();

  const color = $derived(PLAYLIST_COLORS[colorIndex]);
  const icon = $derived(PLAYLIST_ICONS[iconIndex]);
  // Libellé traduit d'une icône, d'après son id (« mynaui:heart » → heart).
  const iconLabel = (id: string) => $t(`playlist_icons.${id.split(":")[1]}`);

  const champ = "w-full px-4 rounded-xl text-sm outline-none transition-colors disabled:opacity-60 bg-(--rg-champ) text-(--rg-tx) placeholder:text-(--rg-ph) border";
  const bordNormal = "border-(--rg-bd) hover:border-(--rg-bd2) rg-field";
  const etiquette = "text-[11px] font-bold uppercase tracking-[0.1em] text-(--rg-mu)";
</script>

<div class="space-y-6">
  <!-- La playlist telle qu'elle apparaîtra -->
  <div class="flex items-center gap-4 p-3.5 rounded-2xl border transition-colors"
       style="border-color: color-mix(in oklab, {color} 30%, transparent); background: linear-gradient(135deg, color-mix(in oklab, {color} 12%, transparent), transparent);">
    <span class="w-12 h-12 shrink-0 rounded-xl flex items-center justify-center transition-colors"
          style="background: color-mix(in oklab, {color} 16%, transparent); border: 1px solid color-mix(in oklab, {color} 30%, transparent); color: {color};">
      <Icon icon={icon.id} width="24" />
    </span>
    <div class="min-w-0">
      <p class="text-[15px] font-bold truncate text-(--rg-tx)">{name.trim() || apercuNom}</p>
      <p class="mt-0.5 text-xs text-(--rg-mu)">{apercuSous}</p>
    </div>
  </div>

  <div class="flex flex-col gap-2">
    <label for="pl_name" class={etiquette}>{$t("forms.name")} <span class="text-red-500">*</span></label>
    <!-- svelte-ignore a11y_autofocus -->
    <input id="pl_name" type="text" autocomplete="off" autofocus bind:value={name} placeholder={namePlaceholder} {disabled}
           onkeydown={(e) => { if (e.key === "Enter") onsubmit(); }} class="{champ} h-11 {error ? 'border-red-500/60 focus:border-red-500' : bordNormal}" />
    {#if error}
      <p class="flex items-center gap-1.5 text-xs text-red-600 dark:text-red-400">
        <Icon icon="material-symbols:error-outline-rounded" width="15" class="shrink-0" />{error}
      </p>
    {/if}
  </div>

  <div class="flex flex-col gap-2">
    <label for="pl_desc" class={etiquette}>
      {$t("forms.description")} <span class="normal-case font-medium tracking-normal text-(--rg-mu2)">{$t("forms.optional")}</span>
    </label>
    <textarea id="pl_desc" rows="2" bind:value={description} placeholder={$t("forms.description_placeholder")} {disabled}
              class="{champ} {bordNormal} py-3 resize-none"></textarea>
  </div>

  <div class="grid grid-cols-[auto_1fr] items-center gap-x-5 gap-y-3.5">
    <span class={etiquette}>{$t("forms.color")}</span>
    <div class="flex flex-wrap gap-2">
      {#each PLAYLIST_COLORS as c, i (c)}
        <button type="button" aria-label={$t("forms.color_aria").replace("{color}", c)} aria-pressed={colorIndex === i}
                class="w-6 h-6 rounded-full cursor-pointer transition-transform hover:scale-110
                       {colorIndex === i ? 'ring-2 ring-offset-2 ring-(--rg-tx) ring-offset-(--rg-carte) scale-110' : ''}"
                style="background: {c}" onclick={() => (colorIndex = i)}></button>
      {/each}
    </div>
    <span class={etiquette}>{$t("forms.icon")}</span>
    <div class="flex flex-wrap gap-1">
      {#each PLAYLIST_ICONS as ic, i (ic.id)}
        <button type="button" title={iconLabel(ic.id)} aria-label={iconLabel(ic.id)} aria-pressed={iconIndex === i}
                class="w-9 h-9 flex items-center justify-center rounded-xl cursor-pointer transition-colors
                       {iconIndex === i ? 'text-white' : 'text-(--rg-mu) hover:bg-(--rg-hover) hover:text-(--rg-tx)'}"
                style={iconIndex === i ? `background: ${color}` : ""} onclick={() => (iconIndex = i)}>
          <Icon icon={ic.id} width="18" />
        </button>
      {/each}
    </div>
  </div>
</div>
