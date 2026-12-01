<script lang="ts">
  // Ancien formulaire de playlist, gardé pour ses appelants (menu des morceaux) : il ouvre
  // désormais les popins de la 0.4, création ou modification.
  import AddPlaylistPopin from "./popin/AddPlaylistPopin.svelte";
  import EditPlaylistPopin from "./popin/EditPlaylistPopin.svelte";
  import type { Playlist } from "$lib/types/response/playlist";

  let { playlist = null, oncreated = null }: { playlist?: Playlist | null; oncreated?: ((created: Playlist) => void) | null } = $props();
</script>

{#if playlist}
  <EditPlaylistPopin {playlist} />
{:else}
  <AddPlaylistPopin apresCreation={oncreated ?? undefined} />
{/if}
