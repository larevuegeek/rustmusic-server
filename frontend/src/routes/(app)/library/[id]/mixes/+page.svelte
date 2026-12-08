<script lang="ts">
  // Tous les mix de la bibliothèque (0.4) : pour vous, les vôtres, un par genre, un par décennie.
  // En grille (cartes) ou en liste (lignes), avec le bouton de vue habituel ; « Sélectionner »
  // coche des mix entiers (les titres de leur tirage du jour).
  import Icon from "@iconify/svelte";
  import { onDestroy } from "svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { t } from "$lib/i18n/i18n";
  import { libraryHeader } from "$lib/stores/library/libraryHeader";
  import { renew } from "$lib/stores/mix/mix.store";
  import { mixesForYou, mixGenres, decadeMixes, createdMixes, type SpecMix } from "$lib/config/mixes";
  import { actionsMix } from "$lib/actions/mix/MixAction";
  import { handleRandomMix } from "$lib/actions/library/PlayAction";
  import ToolbarButton from "$lib/components/ui/button/ToolbarButton.svelte";
  import ViewModeSwitch from "$lib/components/ui/input/ViewModeSwitch.svelte";
  import SelectionToggle from "$lib/components/ui/selection/SelectionToggle.svelte";
  import MixCard from "$lib/components/mix/MixCard.svelte";
  import MixListRow from "$lib/components/mix/MixListRow.svelte";
  import { viewMode } from "$lib/stores/library/viewMode.store";
  import type { Playlist } from "$lib/types/response/playlist";

  let { data } = $props();

  const libraryId = $derived(data.library.id);

  const pourVous = $derived(mixesForYou(data.mixGenres, data.hires, $t));
  // Les mix créés sont des playlists auto « mix » du profil (layout de l'application).
  const perso = $derived(createdMixes((page.data.playlists ?? []) as Playlist[], $t));
  // Les genres déjà mis en avant ne reviennent pas plus bas.
  const parGenre = $derived(mixGenres(data.mixGenres, $t).filter((m) => !pourVous.some((p) => p.cle === m.cle)));
  const decennies = $derived(decadeMixes(data.albums, $t).reverse());

  /**
   * Créer un mix : la 0.4 ouvrait l'éditeur de règles en popin ; sur le serveur c'est
   * une page. `?mix=1` demande à l'éditeur d'envoyer `is_mix: true` (accepté par
   * POST /api/playlists/smart).
   */
  function newMix() {
    goto("/playlist/smart/new?mix=1");
  }

  // En-tête de bibliothèque : « Créer un mix » à la place de l'action par défaut, et le compte des mix.
  const total = $derived(pourVous.length + perso.length + parGenre.length + decennies.length);
  $effect(() => {
    const [n, p] = [total, perso.length];
    libraryHeader.update(() => ({
      action: { cle: "mix_view.create", icone: "material-symbols:add-rounded", lancer: async () => newMix() },
      chiffres: [
        { n, un: "library_head.mixes_one", plusieurs: "library_head.mixes_n" },
        { n: p, un: "library_head.own_mixes_one", plusieurs: "library_head.own_mixes_n" },
      ],
    }));
  });
  onDestroy(() => libraryHeader.update((h) => ({ ...h, action: null, chiffres: null })));

  const enListe = $derived($viewMode === "list");
  const grille = $derived(enListe ? "flex flex-col" : "grid grid-cols-[repeat(auto-fill,minmax(190px,1fr))] gap-x-5 gap-y-7");
  const grilleDecennies = $derived(enListe ? "flex flex-col" : "grid grid-cols-[repeat(auto-fill,minmax(160px,1fr))] gap-x-5 gap-y-7");
</script>

{#snippet titre(texte: string, sous: string)}
  <div class="flex items-baseline gap-3 mb-4">
    <h2 class="text-[22px] font-extrabold tracking-[-0.01em] text-(--rg-tx)">{texte}</h2>
    <span class="text-[13px] text-(--rg-mu)">{sous}</span>
  </div>
{/snippet}

{#snippet cartes(liste: SpecMix[], variante: "carre" | "decennie")}
  {#each liste as s (s.cle)}
    {#if enListe}
      <MixListRow {libraryId} cle={s.cle} source={s.source} type={s.type} nom={s.nom} aide={s.aide} h={s.h}
                  court={variante === "decennie" ? s.court : ""} actions={actionsMix(s, libraryId)} />
    {:else}
      <MixCard {libraryId} cle={s.cle} source={s.source} type={s.type} nom={s.nom} aide={s.aide} h={s.h}
               {variante} pre={s.pre} court={s.court} actions={actionsMix(s, libraryId)} />
    {/if}
  {/each}
{/snippet}

<div class="flex flex-col h-full">
  <!-- ─── Outils ─── -->
  <div class="shrink-0 flex flex-wrap items-center gap-2.5 pl-4 md:pl-8 pr-4 md:pr-14 py-3">
    <span class="flex-1 text-[13px] text-(--rg-mu)">{$t("mix_view.for_you_desc")}</span>
    <!-- Cent titres au hasard : le mix aléatoire de l'en-tête de la 0.4, gardé ici. -->
    <ToolbarButton icon="material-symbols:shuffle-rounded" label={$t("player.shuffle")} onclick={() => handleRandomMix(libraryId)} />
    <ToolbarButton icon="material-symbols:refresh-rounded" label={$t("mix_view.redraw_all")} onclick={() => renew(libraryId)} />
    <ViewModeSwitch />
    <SelectionToggle />
  </div>

  <div class="flex-1 min-h-0 overflow-y-auto scrollbar-app pl-4 md:pl-8 pr-10 md:pr-14 pb-16">
    <div class="@container flex flex-col gap-12 pt-3">
      {#if pourVous.length > 0}
        <section>
          {@render titre($t("home.for_you"), $t("home.for_you_desc"))}
          <div class={grille}>{@render cartes(pourVous, "carre")}</div>
        </section>
      {/if}

      <section>
        {@render titre($t("mix_view.yours"), $t("mix_view.yours_desc"))}
        <div class={grille}>
          {@render cartes(perso, "carre")}
          {#if enListe}
            <!-- Créer : une ligne en pointillés à la suite des mix. -->
            <button type="button" onclick={newMix}
                    class="group mt-1 flex items-center gap-4.5 py-2 pl-2 pr-3 rounded-xl text-left cursor-pointer transition-colors hover:bg-(--rg-carte)">
              <span class="w-14 h-14 shrink-0 rounded-[9px] border-2 border-dashed flex items-center justify-center
                           border-(--rg-bd2) text-(--rg-g) transition-colors group-hover:border-(--rg-g)">
                <Icon icon="material-symbols:add-rounded" width="26" />
              </span>
              <span class="flex flex-col min-w-0">
                <span class="text-base font-bold text-(--rg-tx)">{$t("mix_view.create")}</span>
                <span class="text-[13px] text-(--rg-mu) truncate">{$t("mix_view.create_desc")}</span>
              </span>
            </button>
          {:else}
          <!-- Créer : une carte vide à la place d'un mix. -->
          <button type="button" onclick={newMix} class="group min-w-0 flex flex-col gap-3 text-left cursor-pointer">
            <span class="aspect-square w-full rounded-2xl border-2 border-dashed flex flex-col items-center justify-center gap-3 px-5 text-center
                         border-(--rg-bd2) text-(--rg-mu) transition-colors group-hover:border-(--rg-g) group-hover:text-(--rg-gtx)">
              <span class="w-14 h-14 rounded-full flex items-center justify-center bg-(--rg-gbg) text-(--rg-g)">
                <Icon icon="material-symbols:add-rounded" width="30" />
              </span>
              <span class="text-[15px] font-bold text-(--rg-tx)">{$t("mix_view.create")}</span>
            </span>
            <span class="px-0.5 text-[13px] leading-snug text-(--rg-mu)">{$t("mix_view.create_desc")}</span>
          </button>
          {/if}
        </div>
      </section>

      {#if parGenre.length > 0}
        <section>
          {@render titre($t("mix_view.by_genre"), $t("mix_view.by_genre_desc"))}
          <div class={grille}>{@render cartes(parGenre, "carre")}</div>
        </section>
      {/if}

      {#if decennies.length > 0}
        <section>
          {@render titre($t("home.decades"), $t("home.decades_desc"))}
          <div class={grilleDecennies}>{@render cartes(decennies, "decennie")}</div>
        </section>
      {/if}
    </div>
  </div>
</div>
