<script lang="ts">
  // Un interrupteur du panneau Filtres en carte (icône, libellé, nombre), deux par ligne en tête.
  import Icon from "@iconify/svelte";
  import ToggleSwitch from "$lib/components/ui/input/ToggleSwitch.svelte";

  let { icon, label, desc = null, checked, ontoggle }: { icon: string; label: string; desc?: string | null; checked: boolean; ontoggle: () => void } = $props();
</script>

<div class="min-w-0 flex items-center gap-2.5 px-2.5 py-1.5 rounded-xl border-[1.5px] transition-colors
            {checked ? 'bg-(--rg-gbg) border-(--rg-g)' : 'bg-(--rg-s2) border-transparent'}">
  <span class="w-7 h-7 shrink-0 rounded-lg flex items-center justify-center border {checked ? 'border-(--rg-gbd) text-(--rg-gtx)' : 'border-(--rg-bd2) text-(--rg-mu)'}">
    <Icon {icon} width="16" />
  </span>
  <div class="min-w-0 flex-1">
    <b class="block truncate text-[13px] font-semibold text-(--rg-tx)">{label}</b>
    {#if desc}<small class="block truncate text-[11.5px] text-(--rg-mu)">{desc}</small>{/if}
  </div>
  <ToggleSwitch {checked} {label} size="sm" onclick={ontoggle} />
</div>
