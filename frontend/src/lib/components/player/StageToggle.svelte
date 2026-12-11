<script lang="ts">
    // Panneau File / Paroles (#71, #81) : affiche ou masque le lecteur « En cours » à gauche.
    // Le choix est un réglage du profil, retrouvé aux prochaines ouvertures. Seulement sur
    // un écran assez large pour les deux panneaux.
    import Icon from "@iconify/svelte";

    import { t } from "$lib/i18n/i18n";
    import StageDisplayMenu from "./StageDisplayMenu.svelte";
    import { setStage, stageAvailable, stageEnabled } from "$lib/stores/ui/nowPlayingStage.store";

    const label = $derived($t($stageEnabled ? "player.stage_hide" : "player.stage_show"));
</script>

{#if $stageAvailable}
    <!-- Même gabarit que les outils voisins, sur la pochette floutée ; en couleur quand le lecteur est affiché. -->
    <button type="button" onclick={() => setStage(!$stageEnabled)} aria-pressed={$stageEnabled} title={label} aria-label={label}
            class="w-8 h-8 rounded-md flex items-center justify-center cursor-pointer transition-colors hover:bg-white/10
                   {$stageEnabled ? 'text-accent-300' : 'text-white/60 hover:text-white'}">
        <Icon icon="material-symbols:left-panel-open-outline-rounded" width={17} />
    </button>
{/if}
<StageDisplayMenu />
