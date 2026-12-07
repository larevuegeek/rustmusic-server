<script lang="ts">
  // Carte d'une playlist (0.4) : mosaïque, nom, nature et taille ; la punaise l'épingle dans la barre.
  // L'accueil n'en passe que l'essentiel : sans punaise, menu ni sélection, la carte reste un lien.
  import Icon from "@iconify/svelte";
  import { t } from "$lib/i18n/i18n";
  import CoverImg from "$lib/components/ui/image/CoverImg.svelte";
  import SelectionCheck from "$lib/components/ui/selection/SelectionCheck.svelte";
  import { selectionStore } from "$lib/stores/library/selection.store";

  let {
    href,
    nom,
    sousTitre,
    couleur,
    icone,
    couvertures = [],
    auto = false,
    epinglee = null,
    onepingler,
    onmenu,
    liste = false,
    selected = false,
    onselect,
    onlire,
  }: {
    href: string;
    nom: string;
    sousTitre: string;
    couleur: string;
    icone: string;
    couvertures?: string[];
    auto?: boolean;
    /** `null` : pas de punaise (Titres aimés, Récents, accueil). */
    epinglee?: boolean | null;
    onepingler?: () => void;
    onmenu?: (x: number, y: number) => void;
    /** Ligne de liste plutôt que carte. */
    liste?: boolean;
    /** Mode sélection : cochée ou non, et quoi faire au clic (sinon la carte n'est pas cochable). */
    selected?: boolean;
    onselect?: () => void;
    /** ▶ au survol de la carte : lance la playlist sans l'ouvrir. */
    onlire?: () => void;
  } = $props();

  // En mode sélection, la carte coche au lieu d'ouvrir la playlist.
  const selecting = $derived($selectionStore.active && !!onselect);
  function open(e: MouseEvent) {
    if (!selecting) return;
    e.preventDefault();
    onselect?.();
  }

  function menu(e: MouseEvent) {
    if (!onmenu) return;
    e.preventDefault();
    onmenu(e.clientX, e.clientY);
  }
  function togglePin(e: MouseEvent) {
    e.preventDefault();
    e.stopPropagation();
    onepingler?.();
  }
  // Clavier : la touche Menu ouvre le même menu qu'un clic droit
  function clavier(e: KeyboardEvent) {
    if (!onmenu || !(e.key === "ContextMenu" || (e.shiftKey && e.key === "F10"))) return;
    e.preventDefault();
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    onmenu(r.left + 24, r.top + 24);
  }
</script>

<!-- Mosaïque dès quatre pochettes, une seule sinon, et à défaut la couleur et l'icône de la playlist. -->
{#snippet mosaique(classe: string, tailleIcone: number, taille: "thumb" | "full")}
  <span class="relative block overflow-hidden isolate {classe}" style="background: linear-gradient(140deg, {couleur}, color-mix(in oklab, {couleur} 45%, black))">
    {#if couvertures.length >= 4}
      <span class="absolute inset-0 grid grid-cols-2 grid-rows-2 gap-px bg-black/20">
        {#each couvertures.slice(0, 4) as c (c)}<CoverImg path={c} alt="" size="thumb" class="w-full h-full object-cover" />{/each}
      </span>
    {:else if couvertures.length > 0}
      <CoverImg path={couvertures[0]} alt="" size={taille} class="absolute inset-0 w-full h-full object-cover" />
    {:else}
      <span class="absolute inset-0 flex items-center justify-center text-white/90"><Icon icon={icone} width={tailleIcone} /></span>
    {/if}
    <span class="absolute inset-0 ring-1 ring-inset ring-black/8 dark:ring-white/8 pointer-events-none" style="border-radius: inherit"></span>
  </span>
{/snippet}

<!-- La punaise est posée à côté du lien, pas dedans : un bouton dans un lien serait invalide. -->
{#snippet punaiseBouton(classe: string, taille: number)}
  {#if epinglee != null}
    <button type="button" onclick={togglePin} title={epinglee ? $t("sidebar.unpin") : $t("sidebar.pin")} aria-label={epinglee ? $t("sidebar.unpin") : $t("sidebar.pin")} aria-pressed={epinglee}
            class="flex items-center justify-center rounded-full cursor-pointer transition {classe}">
      <Icon icon={epinglee ? "material-symbols:keep-rounded" : "material-symbols:keep-outline-rounded"} width={taille} />
    </button>
  {/if}
{/snippet}

{#if liste}
  <div class="group flex items-center gap-2 rounded-xl hover:bg-(--rg-hover) transition-colors">
    <a {href} class="flex-1 min-w-0 flex items-center gap-3.5 px-2 py-2" oncontextmenu={menu} onclick={open} onkeydown={clavier}>
      {#if selecting}<SelectionCheck coche={selected} />{/if}
      {@render mosaique("w-12 h-12 shrink-0 rounded-lg", 22, "thumb")}
      <span class="flex-1 min-w-0">
        <span class="flex items-center gap-2">
          <span class="truncate text-[15px] font-semibold text-(--rg-tx)">{nom}</span>
          {#if auto}<Icon icon="material-symbols:auto-awesome-outline-rounded" width="15" class="shrink-0 text-violet-500 dark:text-violet-300" />{/if}
        </span>
        <span class="block truncate text-[13px] text-(--rg-mu)">{sousTitre}</span>
      </span>
    </a>
    {#if !selecting}{@render punaiseBouton(`shrink-0 mr-2 w-9 h-9 ${epinglee ? "text-(--rg-gtx)" : "text-(--rg-mu2) opacity-0 group-hover:opacity-100 focus-visible:opacity-100 hover:text-(--rg-tx)"}`, 19)}{/if}
  </div>
{:else}
  <div class="group relative min-w-0">
    <a {href} class="min-w-0 flex flex-col gap-2.5" oncontextmenu={menu} onclick={open} onkeydown={clavier}>
      <span class="relative block">
        {@render mosaique("aspect-square w-full rounded-2xl shadow-[0_10px_26px_rgba(0,0,0,0.18)] dark:shadow-[0_10px_26px_rgba(0,0,0,0.5)] transition-transform duration-200 group-hover:-translate-y-0.5", 44, "full")}
        {#if auto}
          <span class="absolute left-2 top-2 h-6 px-2 inline-flex items-center gap-1 rounded-full text-[11px] font-bold bg-black/55 text-white backdrop-blur-sm">
            <Icon icon="material-symbols:auto-awesome-rounded" width="13" />{$t("playlists_view.smart_badge")}
          </span>
        {/if}
        {#if selecting}
          {#if selected}<span class="absolute inset-0 rounded-2xl ring-3 ring-inset ring-(--rg-g) pointer-events-none"></span>{/if}
          <span class="absolute right-2 top-2 w-6 h-6 rounded-[7px] border-2 flex items-center justify-center
                       {selected ? 'bg-(--rg-g) border-(--rg-g) text-(--rg-on-g)' : 'bg-black/35 border-white/80 text-transparent'}">
            <Icon icon="material-symbols:check-rounded" width="16" />
          </span>
        {/if}
      </span>
      <span class="min-w-0 px-0.5">
        <span class="block truncate text-[15px] font-bold text-(--rg-tx)">{nom}</span>
        <span class="block truncate text-[13px] text-(--rg-mu)">{sousTitre}</span>
      </span>
    </a>
    {#if onlire && !selecting}
      <!-- Sur la mosaïque (carré de la largeur de la carte), à côté du lien et non dedans. -->
      <div class="absolute inset-x-0 top-0 aspect-square pointer-events-none">
        <button type="button" onclick={onlire} title={$t("playlist.play")} aria-label={`${$t("playlist.play")} ${nom}`}
                class="pointer-events-auto absolute right-3 bottom-3 w-12 h-12 rounded-full bg-accent-500 text-(--rg-on-g) cursor-pointer flex items-center justify-center
                     shadow-[0_8px_20px_rgba(0,0,0,0.4)] transition-all duration-200 hover:scale-105
                     opacity-0 translate-y-1.5 group-hover:opacity-100 group-hover:translate-y-0 focus-visible:opacity-100 focus-visible:translate-y-0">
          <Icon icon="mynaui:play-solid" width={20} />
        </button>
      </div>
    {/if}
    {#if !selecting}{@render punaiseBouton(`absolute right-2 top-2 w-8 h-8 bg-black/55 text-white backdrop-blur-sm hover:bg-black/75 ${epinglee ? "" : "opacity-0 group-hover:opacity-100 focus-visible:opacity-100"}`, 17)}{/if}
  </div>
{/if}
