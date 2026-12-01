<script lang="ts">
  // Lien direct vers une nouvelle playlist intelligente : la 0.4 l'ouvre en popin, l'adresse
  // reste pour les liens existants et montre le même compositeur en page.
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { t } from "$lib/i18n/i18n";
  import SmartPlaylistPage from "$lib/components/playlist/smart/SmartPlaylistPage.svelte";

  // « Créer un mix » (page des mix de la bibliothèque) : ?mix=1, enregistré avec is_mix
  const mix = page.url.searchParams.get("mix") === "1";

  const fin = (id: number | null) => (id != null ? goto(`/playlist/${id}`) : history.length > 1 ? history.back() : goto("/playlists"));
</script>

<SmartPlaylistPage title={mix ? $t("mix_view.create_cta") : $t("playlist.new_smart")} {mix} onclose={fin} />
