<script lang="ts" module>
  /** Une barre : libellé (lien facultatif), nombre, couleur. */
  export type Barre = { cle: string; label: string; n: number; couleur: string; href: string | null };
</script>

<script lang="ts">
  // Carte de données des fiches (mix, niveau de qualité) : un titre, puis une barre par
  // élément, longue en proportion du plus gros ; à droite, le nombre et la part du total.
  import Icon from "@iconify/svelte";
  import { formatNumber } from "$lib/utils/format";

  let { titre, icone, barres, total }: {
    titre: string;
    icone: string;
    barres: Barre[];
    /** Le tout dont on donne la part (titres du tirage, albums du niveau…). */
    total: number;
  } = $props();

  const max = $derived(Math.max(1, ...barres.map((b) => b.n)));
  const part = (n: number) => (total ? (n / total) * 100 : 0);
</script>

<section class="rounded-2xl border border-(--rg-bd) bg-(--rg-carte) p-4.5 flex flex-col gap-3 min-w-0">
  <h3 class="flex items-center gap-2 text-[13px] font-bold uppercase tracking-[0.08em] text-(--rg-tx2)">
    <Icon icon={icone} width="17" class="text-(--rg-mu)" />{titre}
  </h3>
  <ul class="flex flex-col gap-2.5">
    {#each barres as b (b.cle)}
      <li class="flex flex-col gap-1">
        <div class="flex items-baseline justify-between gap-3 text-[13px]">
          {#if b.href}
            <a href={b.href} class="truncate font-semibold text-(--rg-tx) hover:underline">{b.label}</a>
          {:else}
            <span class="truncate font-semibold text-(--rg-tx2)">{b.label}</span>
          {/if}
          <span class="shrink-0 tabular-nums text-(--rg-mu)">{formatNumber(b.n)} · {formatNumber(part(b.n), 0)} %</span>
        </div>
        <div class="h-1.5 rounded-full overflow-hidden bg-(--rg-s2)">
          <i class="block h-full rounded-full" style="width: {(b.n / max) * 100}%; background: {b.couleur}"></i>
        </div>
      </li>
    {/each}
  </ul>
</section>
