<script lang="ts">
  // Menu « … » d'un compositeur (carte, ligne), 0.4 : ses morceaux chargés à la demande.
  import CollectionContextMenu from "$lib/components/ui/contextmenu/CollectionContextMenu.svelte";
  import { handleComposerPlay } from "$lib/actions/library/PlayAction";
  import { groupTracks } from "$lib/utils/selectionGroups";

  let { libraryId, name, x, y, onclose }: { libraryId: number; name: string; x: number; y: number; onclose: () => void } = $props();
</script>

<CollectionContextMenu title={name} type="composer" {libraryId} {x} {y} {onclose}
                       loadTracks={() => groupTracks("composer", libraryId, name)}
                       onshuffle={() => void handleComposerPlay(libraryId, name, true)} />
