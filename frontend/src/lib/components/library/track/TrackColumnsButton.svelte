<script lang="ts">
  // Bouton « Colonnes » et sa popin (0.4) : colonnes et largeurs du tableau des titres,
  // préférences du profil partagées par toutes les vues.
  import { t } from "$lib/i18n/i18n";
  import { trackPrefs } from "$lib/stores/library/trackColumns.store";
  import { shownKeys } from "$lib/config/trackColumns";
  import ToolbarButton from "$lib/components/ui/button/ToolbarButton.svelte";
  import TrackColumnsPopin from "$lib/components/library/common/popin/TrackColumnsPopin.svelte";

  let { libraryId, avecLibelle = false }: { libraryId: number | null; avecLibelle?: boolean } = $props();

  let ouverte = $state(false);
</script>

<ToolbarButton icon="material-symbols:view-column-outline-rounded" label={avecLibelle ? $t("album_view.columns") : undefined}
               title={$t("tracks_view.columns")} onclick={() => (ouverte = true)} />

{#if ouverte}
  <TrackColumnsPopin
    bind:open={ouverte}
    {libraryId}
    colonnes={shownKeys($trackPrefs.track_columns)}
    onchange={(c) => trackPrefs.set("track_columns", JSON.stringify(c))}
    onresetwidths={() => trackPrefs.set("track_column_widths", "{}")}
  />
{/if}
