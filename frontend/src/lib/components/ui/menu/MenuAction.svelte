<script lang="ts">
  // Action riche d'un menu (0.4) : tuile d'icône, titre et une ligne qui dit ce qu'elle fait ;
  // `fin` : flèche ou compteur, `alerte` : tuile ambrée, `tourne` : tâche en cours (un anneau remplace
  // l'icône), `progression` : son pourcentage, s'il est connu.
  import Icon from "@iconify/svelte";

  let {
    icon,
    title,
    description,
    disabled = false,
    fin,
    alerte = false,
    tourne = false,
    progression,
    danger = false,
    onclick,
  }: {
    icon: string;
    title: string;
    description: string;
    disabled?: boolean;
    fin?: "fleche" | number;
    alerte?: boolean;
    tourne?: boolean;
    progression?: number;
    danger?: boolean;
    onclick: () => void;
  } = $props();
</script>

<button type="button" role="menuitem" {disabled} {onclick}
        class="group/a w-full flex items-center gap-3 p-2 rounded-[10px] text-left cursor-pointer transition-colors
               disabled:cursor-default disabled:hover:bg-transparent
               {danger ? 'hover:bg-red-500/8' : 'hover:bg-(--rg-s2) dark:hover:bg-white/5'}">
  <span class="w-8.5 h-8.5 shrink-0 rounded-[9px] border flex items-center justify-center transition-colors
               {tourne
                 ? 'bg-(--rg-gbg) border-(--rg-gbd)'
                 : danger
                 ? 'bg-red-500/8 border-red-500/20 group-hover/a:bg-red-500/15 group-hover/a:border-red-500/35'
                 : 'bg-(--rg-s2) border-(--rg-bd) dark:bg-[#232a26] dark:border-[#2b332f] group-enabled/a:group-hover/a:bg-(--rg-gbg) group-enabled/a:group-hover/a:border-(--rg-gbd)'}">
    {#if tourne}
      <span class="w-4 h-4 rounded-full border-2 border-(--rg-g)/25 border-t-(--rg-g) animate-spin motion-reduce:animate-none" aria-hidden="true"></span>
    {:else}
      <Icon {icon} width="18" class={danger ? 'text-red-600 dark:text-red-400' : alerte ? 'text-(--rg-am)' : 'text-(--rg-tx2) group-enabled/a:group-hover/a:text-(--rg-g) group-disabled/a:text-(--rg-mu2)'} />
    {/if}
  </span>
  <span class="flex-1 min-w-0">
    <span class="block text-[13px] font-semibold {danger ? 'text-red-600 dark:text-red-400' : 'text-(--rg-tx) group-disabled/a:text-(--rg-mu)'}">{title}</span>
    <span class="block mt-0.5 truncate text-[11.5px] leading-snug text-(--rg-mu)">{description}</span>
  </span>
  {#if tourne && progression !== undefined}
    <span class="shrink-0 px-1.75 py-0.5 rounded-[9px] font-mono text-[11px] font-bold tabular-nums bg-(--rg-gbg) text-(--rg-gtx)">{progression} %</span>
  {:else if fin === "fleche"}
    <Icon icon="material-symbols:arrow-forward-rounded" width="16" class="shrink-0 text-(--rg-mu2) transition-transform group-hover/a:translate-x-0.5 group-hover/a:text-(--rg-tx2)" />
  {:else if typeof fin === "number" && fin > 0}
    <span class="shrink-0 px-1.75 py-0.5 rounded-[9px] font-mono text-[11px] font-bold bg-(--rg-ambg) text-(--rg-am)">{fin.toLocaleString()}</span>
  {/if}
</button>
