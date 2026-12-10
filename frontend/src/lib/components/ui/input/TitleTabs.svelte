<script lang="ts">
  // Rayons d'une vue en grands titres (Tous les artistes · Artistes d'album · Compositeurs) :
  // l'actif en clair avec son nombre en vert, les autres estompés. Au-dessus de la barre
  // d'outils, comme une rubrique ; plus petits quand la place manque.
  let {
    value,
    options,
    label,
    onchange,
    class: classes = "",
  }: {
    value: string;
    options: { value: string; label: string; count?: string }[];
    /** Nom du groupe pour les lecteurs d'écran. */
    label: string;
    onchange: (value: string) => void;
    class?: string;
  } = $props();
</script>

<div class="@container {classes}">
  <div class="flex flex-wrap items-baseline gap-x-5.5 gap-y-1" role="radiogroup" aria-label={label}>
    {#each options as option (option.value)}
      {@const actif = option.value === value}
      <button type="button" role="radio" aria-checked={actif} onclick={() => onchange(option.value)}
              class="inline-flex items-start gap-1 p-0 bg-transparent border-0 cursor-pointer whitespace-nowrap rounded-md
                     text-[26px] @max-xl:text-[20px] font-extrabold tracking-[-0.02em] leading-tight transition-colors duration-200
                     focus-visible:outline-2 focus-visible:outline-offset-4 focus-visible:outline-(--rg-g)
                     {actif ? 'text-(--rg-tx)' : 'text-(--rg-mu2) hover:text-(--rg-tx2)'}">
        {option.label}
        {#if option.count}
          <sup class="top-0 mt-1 text-xs font-bold tracking-normal tabular-nums {actif ? 'text-(--rg-gtx)' : 'text-(--rg-mu2)'}">{option.count}</sup>
        {/if}
      </button>
    {/each}
  </div>
</div>
