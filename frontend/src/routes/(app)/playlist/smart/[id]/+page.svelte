<script lang="ts">
  // Lien direct vers les règles d'une playlist intelligente (ou d'un mix) : le compositeur de la
  // 0.4 en page ; on revient d'où l'on venait une fois enregistré.
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { t } from "$lib/i18n/i18n";
  import SmartPlaylistPage from "$lib/components/playlist/smart/SmartPlaylistPage.svelte";

  const id = $derived(Number(page.params.id));
  const fin = () => (history.length > 1 ? history.back() : goto(`/playlist/${id}`));
</script>

{#key id}
  <SmartPlaylistPage title={$t("playlist.new_smart")} playlistId={id} onclose={fin} />
{/key}
