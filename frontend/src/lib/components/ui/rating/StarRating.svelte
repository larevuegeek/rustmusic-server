<script lang="ts">
  import Icon from "@iconify/svelte";
  import { t, tc } from "$lib/i18n/i18n";
  import { sendJson } from "$lib/api/json";
  import { toastFailure } from "$lib/api/notify";
  import { versions } from "$lib/stores/library/versions.store";

  /**
   * Notation en demi-étoiles (0.4) : `value` de 0,5 à 5 par pas d'un demi, `null`
   * « jamais noté ». Enregistrée par PUT /api/libraries/tracks/{id}/rating
   * (n'importe quelle bibliothèque du profil). Recliquer le cran courant efface.
   */
  let {
    trackId,
    value = null,
    size = 12,
    readonly = false,
    ton = "vert",
    videsAuSurvol = false,
    onchange,
  }: {
    trackId?: string;
    value?: number | null;
    size?: number;
    readonly?: boolean;
    /** Couleur des étoiles pleines. */
    ton?: "vert" | "or";
    /** Étoiles vides cachées tant que la ligne (`group`) n'est pas survolée, sauf si une note existe. */
    videsAuSurvol?: boolean;
    onchange?: (rating: number | null) => void;
  } = $props();

  let internalValue = $state<number | null>(null);
  let hoverValue = $state<number | null>(null);
  const current = $derived(hoverValue ?? internalValue ?? 0);

  $effect(() => { internalValue = value ?? null; });

  /** 0 = vide, 1 = moitié, 2 = pleine, pour la n-ième étoile (1 à 5). */
  function fillOf(star: number): 0 | 1 | 2 {
    if (current >= star) return 2;
    if (current >= star - 0.5) return 1;
    return 0;
  }

  async function handleClick(stars: number) {
    if (readonly || !trackId) return;
    const newRating = internalValue === stars ? null : stars;
    const previous = internalValue;
    internalValue = newRating;
    // La note vaut pour toutes les qualités du titre.
    const outcomes = await Promise.all($versions.twins(trackId).map((id) => sendJson(`/api/libraries/tracks/${id}/rating`, "PUT", { rating: newRating })));
    if (!outcomes.every((o) => toastFailure(o))) {
      internalValue = previous;
      return;
    }
    onchange?.(newRating);
  }

  /** 0,5 · 1 · 1,5 · n · n,5 : chaque forme a sa clé, l'accord diffère selon la langue. */
  function label(stars: number): string {
    const n = Math.floor(stars);
    const demi = !Number.isInteger(stars);
    if (n === 0) return $t("actions.stars_half", { n });
    if (demi) return $t(n === 1 ? "actions.stars_one_half" : "actions.stars_n_half", { n });
    return $tc(n, "actions.stars_one", "actions.stars_n", { n });
  }
</script>

<div class="flex items-center gap-0.5" onmouseleave={() => (hoverValue = null)} role="presentation">
  {#each [1, 2, 3, 4, 5] as star (star)}
    {@const fill = fillOf(star)}
    <div class="relative shrink-0 transition-transform duration-100 {readonly ? '' : 'hover:scale-110'}" style="width:{size}px;height:{size}px">
      <!-- Fond : l'étoile vide, toujours présente, sert de contour. -->
      <Icon icon="lucide:star" width={size}
            class="absolute inset-0 text-neutral-300 dark:text-neutral-600
                   {videsAuSurvol && !internalValue && hoverValue === null ? 'opacity-0 group-hover:opacity-100 transition-opacity' : ''}" />

      <!-- Remplissage rogné à mi-largeur pour le demi-cran : les deux moitiés coïncident. -->
      {#if fill > 0}
        <span class="absolute inset-y-0 left-0 overflow-hidden pointer-events-none" style="width:{fill === 1 ? size / 2 : size}px">
          <Icon icon="mynaui:star-solid" width={size}
                class={ton === "or" ? "text-amber-500 dark:text-[#e8c46a]" : "text-green-500 drop-shadow-[0_0_4px_rgba(34,197,94,0.35)]"} />
        </span>
      {/if}

      <!-- Deux zones de clic : la gauche pose le demi-cran, la droite l'étoile pleine. -->
      {#if !readonly}
        <button type="button" class="absolute inset-y-0 left-0 w-1/2 cursor-pointer"
                onmouseenter={() => (hoverValue = star - 0.5)}
                onclick={(e) => { e.stopPropagation(); handleClick(star - 0.5); }}
                ondblclick={(e) => e.stopPropagation()}
                aria-label={label(star - 0.5)}></button>
        <button type="button" class="absolute inset-y-0 right-0 w-1/2 cursor-pointer"
                onmouseenter={() => (hoverValue = star)}
                onclick={(e) => { e.stopPropagation(); handleClick(star); }}
                ondblclick={(e) => e.stopPropagation()}
                aria-label={label(star)}></button>
      {/if}
    </div>
  {/each}
</div>
