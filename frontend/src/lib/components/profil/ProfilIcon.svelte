<script lang="ts">
    // Une icône d'avatar de profil (config/profilIcons), au trait, en `currentColor`.
    import { PROFIL_ICONS } from "$lib/config/profilIcons";

    let { id, class: classe = "w-1/2 h-1/2", trait = 1.8 }: { id: string; class?: string; trait?: number } = $props();
</script>

{#if PROFIL_ICONS[id]}
    <svg class={classe} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width={trait} stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        {@html PROFIL_ICONS[id]}
    </svg>
{/if}
