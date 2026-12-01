<script lang="ts">
  // Récemment joués (0.4) : la page commune des playlists, avec « Vider l'historique ».
  import { page } from "$app/state";
  import { onMount } from "svelte";
  import { t } from "$lib/i18n/i18n";
  import { recent } from "$lib/stores/recent/recent.store";
  import { couverturesPlaylists } from "$lib/stores/playlist/covers.store";
  import { toasts } from "$lib/stores/ui/popin/toast/toast.store";
  import RoundButton from "$lib/components/ui/button/RoundButton.svelte";
  import PlaylistTracksView from "$lib/components/playlist/PlaylistTracksView.svelte";
  import type { Library } from "$lib/types/response/library";

  let { data } = $props();

  // Historique vidé ou morceau retiré ailleurs (accueil) : la page suit le store partagé.
  let vide = $state(false);
  let charge = $state(false);
  onMount(() => void recent.refresh().then(() => (charge = true)));
  const presents = $derived(new Set($recent.map((r) => r.path)));
  const tracks = $derived(vide ? [] : charge ? data.tracks.filter((x) => presents.has(x.path)) : data.tracks);

  const libraries = $derived((page.data.libraries ?? []) as Library[]);
  const libraryId = $derived(libraries.find((l) => l.is_default)?.id ?? libraries[0]?.id ?? 0);

  async function clearHistory() {
    vide = true;
    await recent.clear();
    void couverturesPlaylists.refresh();
    toasts.push({ type: "success", title: $t("playlist_page.history_cleared"), message: $t("playlist_page.history_cleared_desc") });
  }
</script>

<PlaylistTracksView
  title={$t("playlist_page.recent_title")}
  kicker={$t("playlist_page.history")}
  color="#0ea5e9"
  icon="material-symbols:history-rounded"
  {tracks}
  {libraryId}
  emptyTitle={$t("playlist_page.empty_recent")}
  emptyDesc={$t("playlist_page.empty_recent_desc")}
>
  {#snippet actions()}
    {#if tracks.length > 0}
      <RoundButton icon="material-symbols:delete-sweep-outline-rounded" title={$t("playlist_page.clear_history")} onclick={clearHistory} />
    {/if}
  {/snippet}
</PlaylistTracksView>
