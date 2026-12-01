<script lang="ts">
  // Bouton principal des formulaires des réglages (vert d'accent, comme « Activer » de la 0.4) ;
  // `danger` le passe en rouge. Les actions secondaires prennent GhostButton.
  import Icon from "@iconify/svelte";

  let {
    label,
    icon,
    type = "button",
    busy = false,
    disabled = false,
    danger = false,
    onclick,
  }: { label: string; icon?: string; type?: "button" | "submit"; busy?: boolean; disabled?: boolean; danger?: boolean; onclick?: () => void } = $props();
</script>

<button
  {type}
  class="shrink-0 h-9 px-3.5 flex items-center gap-1.5 rounded-lg cursor-pointer transition-[filter,opacity] text-[13px] font-semibold whitespace-nowrap
         hover:brightness-110 disabled:opacity-50 disabled:cursor-default disabled:hover:brightness-100
         focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-(--rg-g)
         {danger ? 'bg-red-600 text-white' : 'bg-(--rg-g) text-white dark:text-(--rg-on-g)'}"
  disabled={disabled || busy}
  {onclick}
>
  {#if icon || busy}<Icon icon={busy ? "material-symbols:progress-activity" : icon!} width="17" class={busy ? "animate-spin" : ""} />{/if}
  {label}
</button>
