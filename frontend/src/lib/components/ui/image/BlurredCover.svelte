<script lang="ts">
  // Fond flouté d'une pochette. Pré-floutée par le serveur (GET /api/covers?size=blur) :
  // un `blur()` CSS se recalculait à chaque pas de la barre de progression.
  // `flou` : flou de l'image pré-calculée (64 px) ; `rayon` : flou CSS du mode « en direct ».
  import { ecoMode } from "#lib/stores/ui/ecoMode.store.ts";
  import { settingsStore } from "#lib/stores/settings/settings.store.ts";
  import { coverUrl } from "#lib/utils/cover.ts";

  let { path, saturation = 1, flou = 4, rayon = 40, class: classe = "" }: {
    path: string | null | undefined;
    saturation?: number;
    flou?: number;
    rayon?: number;
    class?: string;
  } = $props();

  const live = $derived($settingsStore.blurred_backgrounds === "live");

  const src = $derived(live ? coverUrl(path) : coverUrl(path, "blur", { saturation, flou }));

  // Apparition en fondu, comme le FadeImg de la 0.4 ; une image introuvable ne laisse rien.
  // Une nouvelle adresse repart de zéro (pas encore chargée, pas en échec).
  let loaded = $derived.by(() => {
    void src;
    return false;
  });
  let failed = $derived.by(() => {
    void src;
    return false;
  });
</script>

<!-- Mode économe : pas de fond flouté, le bloc garde sa couleur unie. -->
{#if src && !failed && !$ecoMode}
  <img {src} alt="" decoding="async" aria-hidden="true"
       class="transition-opacity duration-500 {loaded ? 'opacity-100' : 'opacity-0!'} {classe}"
       style={live ? `filter: blur(${rayon}px) saturate(${saturation})` : undefined}
       onload={() => (loaded = true)} onerror={() => (failed = true)} />
{/if}
