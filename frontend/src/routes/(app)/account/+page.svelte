<script lang="ts">
  // Accueil au design de RustMusic 0.4 : salutation, reprise, mix, playlists,
  // genres, ajouts récents et historique. Les blocs sont rangés dans une grille et se
  // personnalisent comme dans RustMusic 0.5.3 : glisser, tailles S M L XL, largeur et
  // hauteur à la poignée, dispositions toutes faites, annuler / rétablir.
  import Icon from "@iconify/svelte";
  import { goto } from "$app/navigation";
  import { t, tc } from "$lib/i18n/i18n";
  import { player } from "$lib/stores/player/player.store";
  import { activeProfil } from "$lib/stores/profil/profil.store";
  import { recent } from "$lib/stores/recent/recent.store";
  import { settingsStore } from "$lib/stores/settings/settings.store";
  import { hiddenButtons } from "$lib/config/shownButtons";
  import { popinStore } from "$lib/stores/ui/popin/popin.store";
  import AddLibraryForm from "$lib/components/library/AddLibraryForm.svelte";
  import HomeHeader from "$lib/components/home/HomeHeader.svelte";
  import HomeResume from "$lib/components/home/HomeResume.svelte";
  import HomeWelcome from "$lib/components/home/HomeWelcome.svelte";
  import HomeMixes from "$lib/components/home/HomeMixes.svelte";
  import HomePlaylists from "$lib/components/home/HomePlaylists.svelte";
  import HomeGenres from "$lib/components/home/HomeGenres.svelte";
  import HomeRecentlyAdded from "$lib/components/home/HomeRecentlyAdded.svelte";
  import HomeRecents from "$lib/components/home/HomeRecents.svelte";
  import HomeBlock from "$lib/components/home/HomeBlock.svelte";
  import HomeEditBar from "$lib/components/home/HomeEditBar.svelte";
  import { HOME_WIDGETS, hiddenWidgets, widgetOrder, type HomeWidget } from "$lib/config/homeWidgets";
  import {
    PRESETS, columns, defaultSize, drop, fromSpan, gap, parseHeights, parseSizes, place, presetMatches,
    presetPreview, presetSizes, resizedHeight, rows, span as spanOf, type DropAt, type Heights, type Sizes,
  } from "$lib/config/homeLayout";

  let { data } = $props();

  // Le profil écoute : c'est son nom qu'on salue, à défaut celui du compte
  const profil = $derived(data.me.profils.find((p) => p.id === $activeProfil) ?? data.me.profils[0]);
  const nom = $derived(profil?.name ?? data.me.user.display_name ?? data.me.user.username);

  // Ajouter des dossiers ouvre l'accès à des fichiers du serveur : administrateurs seulement
  const isAdmin = $derived(data.me.user.role === "admin");

  const libraryId = $derived(data.library?.id ?? null);
  // Aucune bibliothèque, ou une bibliothèque encore vide : accueil de bienvenue.
  const accueilVide = $derived(!data.library || (data.stats?.total_tracks ?? data.library.total_tracks) === 0);

  // `!== 'false'` : sans réglage, la section est visible.
  const recentOn = $derived($settingsStore.show_recent_in_home !== "false");
  const montrerRecents = $derived(recentOn && $recent.length > 0);

  // Boutons de l'en-tête masqués dans Apparence › Boutons affichés (#61)
  const boutonsMasques = $derived(hiddenButtons($settingsStore.hidden_buttons));

  // ─── Disposition : ordre, blocs masqués, tailles, hauteurs ───
  const RECENT: HomeWidget = "recently_played";
  const titres = Object.fromEntries(HOME_WIDGETS.map((w) => [w.cle, w.titre])) as Record<HomeWidget, string>;
  const label = (k: HomeWidget) => $t(titres[k]);

  const ordre = $derived(widgetOrder($settingsStore.home_order));
  const masques = $derived(hiddenWidgets($settingsStore.home_hidden).filter((k) => k !== RECENT));
  /** Les blocs masqués, « Récemment joués » compris quand son réglage est coupé. */
  const masquesTous = $derived<HomeWidget[]>(recentOn ? masques : [...masques, RECENT]);
  const taillesEnregistrees = $derived(parseSizes($settingsStore.home_sizes));
  const hauteursEnregistrees = $derived(parseHeights($settingsStore.home_heights));

  let edition = $state(false);
  // Pendant un geste, tailles et hauteurs vivent ici ; écrites au relâchement.
  let taillesGeste = $state<Sizes | null>(null);
  let hauteursGeste = $state<Heights | null>(null);
  const tailles = $derived(taillesGeste ?? taillesEnregistrees);
  const hauteurs = $derived(hauteursGeste ?? hauteursEnregistrees);

  let largeur = $state(0);
  const cols = $derived(columns(largeur || 1200));

  const morceauCourant = $derived($player.queue[$player.index] ?? null);
  /** Hors personnalisation, un bloc sans contenu ne laisse pas de trou. */
  function aContenu(k: HomeWidget): boolean {
    if (k === "resume") return !!morceauCourant || $recent.length > 0;
    if (k === "genres") return data.genres.length > 0;
    if (k === "recently_added") return data.albums.length > 0;
    if (k === RECENT) return $recent.length > 0;
    return true;
  }

  const cles = $derived(ordre.filter((k) => !masquesTous.includes(k)).filter((k) => edition || aContenu(k)));
  const lignes = $derived(rows(cles, tailles, cols));
  const cases = $derived(place(cles, tailles, cols, !edition));
  const seul = (k: HomeWidget) => lignes.some((r) => r.length === 1 && r[0].key === k && r[0].span === cols);

  // ─── Historique : un geste entier s'annule d'un coup ───
  type Snapshot = { order: HomeWidget[]; sizes: Sizes; hidden: HomeWidget[]; recent: boolean; heights: Heights };
  const HISTORY = 60;
  let annuler = $state<Snapshot[]>([]);
  let retablir = $state<Snapshot[]>([]);
  let lumiere = $state<HomeWidget | null>(null);

  const snapshot = (): Snapshot => ({
    order: ordre,
    sizes: taillesEnregistrees,
    hidden: masques,
    recent: recentOn,
    heights: hauteursEnregistrees,
  });
  const pareil = (a: Snapshot, b: Snapshot) => JSON.stringify(a) === JSON.stringify(b);

  /** Une écriture par réglage modifié. */
  function ecrire(s: Snapshot) {
    const c = snapshot();
    const changes: Record<string, string> = {};
    if (JSON.stringify(s.order) !== JSON.stringify(c.order)) changes.home_order = JSON.stringify(s.order);
    if (JSON.stringify(s.hidden) !== JSON.stringify(c.hidden)) changes.home_hidden = JSON.stringify(s.hidden);
    if (s.recent !== c.recent) changes.show_recent_in_home = s.recent ? "true" : "false";
    if (JSON.stringify(s.sizes) !== JSON.stringify(c.sizes)) changes.home_sizes = JSON.stringify(s.sizes);
    if (JSON.stringify(s.heights) !== JSON.stringify(c.heights)) changes.home_heights = JSON.stringify(s.heights);
    if (Object.keys(changes).length) settingsStore.setMany(changes);
  }

  /** Enregistre `next` et garde l'état d'avant dans l'historique. */
  function valider(next: Snapshot) {
    const courant = snapshot();
    if (pareil(next, courant)) return;
    annuler = [...annuler, courant].slice(-HISTORY);
    retablir = [];
    ecrire(next);
  }

  function afficher(k: HomeWidget, on: boolean) {
    const next = snapshot();
    if (k === RECENT) next.recent = on;
    else next.hidden = on ? next.hidden.filter((h) => h !== k) : [...next.hidden.filter((h) => h !== k), k];
    lumiere = on ? k : null;
    valider(next);
  }

  function taille(k: HomeWidget, s: Sizes[HomeWidget]) {
    const next = snapshot();
    next.sizes = { ...next.sizes, [k]: s };
    valider(next);
  }

  function hauteurAuto(k: HomeWidget) {
    const next = snapshot();
    const { [k]: _, ...reste } = next.heights;
    next.heights = reste;
    valider(next);
  }

  function disposition(cle: string) {
    const p = PRESETS.find((x) => x.key === cle);
    if (!p) return;
    valider({
      order: [...p.order],
      sizes: presetSizes(p),
      hidden: p.hidden.filter((k) => k !== RECENT),
      recent: !p.hidden.includes(RECENT),
      heights: {},
    });
  }

  function historique(sens: "annuler" | "retablir") {
    const pile = sens === "annuler" ? annuler : retablir;
    const s = pile[pile.length - 1];
    if (!s) return;
    const courant = snapshot();
    if (sens === "annuler") {
      annuler = annuler.slice(0, -1);
      retablir = [...retablir, courant];
    } else {
      retablir = retablir.slice(0, -1);
      annuler = [...annuler, courant];
    }
    ecrire(s);
  }

  function basculerEdition(on: boolean) {
    edition = on;
    annuler = [];
    retablir = [];
    lumiere = null;
  }

  const presets = $derived(
    PRESETS.map((p) => ({ key: p.key, label: p.label, preview: presetPreview(p), active: presetMatches(p, ordre, taillesEnregistrees, masquesTous) })),
  );
  const blocsMasques = $derived(ordre.filter((k) => masquesTous.includes(k)).map((k) => ({ key: k, label: label(k) })));

  // ─── Glisser un bloc : sur un autre (à côté, ou au-dessus / au-dessous d'un bloc
  //     seul en pleine largeur) ou dans une place libre ───
  let glisse = $state<{ key: HomeWidget; x: number; y: number } | null>(null);
  let cible = $state<DropAt | null>(null);

  function cibleSous(x: number, y: number, k: HomeWidget): DropAt | null {
    const el = document.elementFromPoint(x, y) as HTMLElement | null;
    const libre = el?.closest<HTMLElement>("[data-home-free]");
    if (libre) {
      const after = libre.dataset.homeFree as HomeWidget;
      return after === k ? null : { kind: "free", after };
    }
    const bloc = el?.closest<HTMLElement>("[data-home-block]");
    const target = bloc?.dataset.homeBlock as HomeWidget | undefined;
    if (!bloc || !target || target === k) return null;
    const r = bloc.getBoundingClientRect();
    return bloc.dataset.alone
      ? { kind: "between", target, before: y < r.top + r.height / 2 }
      : { kind: "beside", target, before: x < r.left + r.width / 2 };
  }

  function indice(k: HomeWidget): "left" | "right" | "top" | "bottom" | null {
    if (!cible || cible.kind === "free" || cible.target !== k) return null;
    if (cible.kind === "between") return cible.before ? "top" : "bottom";
    return cible.before ? "left" : "right";
  }

  function commencerGlisse(k: HomeWidget, e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault();
    glisse = { key: k, x: e.clientX, y: e.clientY };
    cible = null;
    const bouger = (ev: PointerEvent) => {
      if (!glisse) return;
      glisse = { ...glisse, x: ev.clientX, y: ev.clientY };
      cible = cibleSous(ev.clientX, ev.clientY, k);
    };
    const finir = (ev: PointerEvent) => {
      window.removeEventListener("pointermove", bouger);
      window.removeEventListener("pointerup", finir);
      window.removeEventListener("pointercancel", finir);
      const at = ev.type === "pointerup" ? cible : null;
      glisse = null;
      cible = null;
      if (!at) return;
      const courant = snapshot();
      const res = drop(courant.order, courant.sizes, masquesTous, k, at, cols);
      valider({ ...courant, order: res.order, sizes: res.sizes });
    };
    window.addEventListener("pointermove", bouger);
    window.addEventListener("pointerup", finir);
    window.addEventListener("pointercancel", finir);
  }

  // ─── Poignées : largeur (en colonnes) et hauteur (aimantée aux voisins) ───
  let bulle = $state<{ key: HomeWidget; texte: string } | null>(null);

  function tailleTexte(n: number): string {
    if (n === 1) return $t("home.size_s");
    if (n >= cols) return $t("home.size_full");
    return $tc(n, "home.size_s", "home.size_n", { n: String(n) });
  }

  function commencerPoignee(k: HomeWidget, axe: "width" | "height", e: PointerEvent, bloc: HTMLElement) {
    if (e.button !== 0) return;
    e.preventDefault();
    const g = gap(cols);
    const pas = (largeur - g * (cols - 1)) / cols + g;
    const depart = { x: e.clientX, y: e.clientY, span: spanOf(taillesEnregistrees[k] ?? defaultSize(k), cols), hauteur: bloc.getBoundingClientRect().height };
    taillesGeste = { ...taillesEnregistrees };
    hauteursGeste = { ...hauteursEnregistrees };

    const bouger = (ev: PointerEvent) => {
      if (axe === "width") {
        const n = Math.round(Math.min(cols, Math.max(1, depart.span + (ev.clientX - depart.x) / pas)));
        const s = fromSpan(n, cols);
        taillesGeste = { ...(taillesGeste ?? taillesEnregistrees), [k]: s };
        bulle = { key: k, texte: `${s} · ${tailleTexte(spanOf(s, cols))}` };
      } else {
        // Voisins de la ligne : la hauteur au départ et les hauteurs choisies.
        const ligne = rows(cles, taillesGeste ?? taillesEnregistrees, cols).find((r) => r.some((c) => c.key === k)) ?? [];
        const voisins = [depart.hauteur, ...ligne.filter((c) => c.key !== k).map((c) => hauteursEnregistrees[c.key]).filter((h): h is number => h !== undefined)];
        const h = Math.round(resizedHeight(depart.hauteur, ev.clientY - depart.y, voisins));
        hauteursGeste = { ...(hauteursGeste ?? hauteursEnregistrees), [k]: h };
        bulle = { key: k, texte: $t("home.height_px").replace("{n}", String(h)) };
      }
    };
    const finir = (ev: PointerEvent) => {
      window.removeEventListener("pointermove", bouger);
      window.removeEventListener("pointerup", finir);
      window.removeEventListener("pointercancel", finir);
      const [s, h] = [taillesGeste, hauteursGeste];
      taillesGeste = null;
      hauteursGeste = null;
      bulle = null;
      if (ev.type !== "pointerup") return;
      const next = snapshot();
      if (s) next.sizes = s;
      if (h) next.heights = h;
      valider(next);
    };
    window.addEventListener("pointermove", bouger);
    window.addEventListener("pointerup", finir);
    window.addEventListener("pointercancel", finir);
  }

  // Le lecteur inscrit chaque morceau lancé dans l'historique : on le relit
  // un instant après, le temps que le serveur l'ait enregistré.
  const cheminCourant = $derived(morceauCourant?.path ?? null);
  $effect(() => {
    if (!cheminCourant) return;
    const timer = setTimeout(() => recent.refresh(), 1500);
    return () => clearTimeout(timer);
  });

  /** La boîte de dossier native de la 0.4 devient le formulaire du serveur. */
  function addMusic() {
    if (!isAdmin) return;
    if (libraryId) goto(`/library/${libraryId}/manage`);
    else popinStore.open($t("library.create_library"), AddLibraryForm, {}, { size: "lg", icon: "lucide:library" });
  }
</script>

<div class="home-maquette py-6 px-4 md:px-10 overflow-y-auto overscroll-contain scrollbar-app" style="height: calc(100vh - 250px);">
  <div class="@container w-full flex flex-col gap-6 pb-10">

    <HomeHeader {nom} {libraryId} stats={data.stats} onajouter={addMusic}
                sousTitre={accueilVide ? $t("home_welcome.subtitle") : null} bouton={!accueilVide && isAdmin && !boutonsMasques.has("home_add_music")}
                {edition} onedition={accueilVide || (boutonsMasques.has("home_customize") && !edition) ? undefined : () => basculerEdition(!edition)} />

    {#if accueilVide || !libraryId}
      <HomeWelcome onajouter={addMusic} peutAjouter={isAdmin} {libraryId} />
      <!-- Les playlists sont au profil : elles s'affichent même sans bibliothèque. -->
      <HomePlaylists couvertures={data.playlistCovers} />
      {#if montrerRecents}
        <HomeRecents />
      {/if}
    {:else}
      {#if edition}
        <HomeEditBar {presets} hidden={blocsMasques} canUndo={annuler.length > 0} canRedo={retablir.length > 0}
                     onpreset={disposition} onshow={(k) => afficher(k, true)}
                     onundo={() => historique("annuler")} onredo={() => historique("retablir")}
                     onreset={() => disposition("rows")} ondone={() => basculerEdition(false)} />
      {/if}

      <div bind:clientWidth={largeur} class="grid items-stretch {cols === 1 ? 'gap-4.5' : cols === 2 ? 'gap-5.5' : 'gap-7'}" class:mt-2={edition}
           style="grid-template-columns: repeat({cols}, minmax(0, 1fr));">
        {#each cases as c (c.kind === "block" ? c.key : `free:${c.after}`)}
          {#if c.kind === "block"}
            {@const k = c.key}
            <HomeBlock key={k} label={label(k)} size={tailles[k] ?? defaultSize(k)} span={c.span} {cols} height={hauteurs[k]}
                       alone={seul(k)} editing={edition} glow={lumiere === k} dragging={glisse?.key === k} hint={indice(k)}
                       bubble={bulle?.key === k ? bulle.texte : null}
                       onsize={(s) => taille(k, s)} onhide={() => afficher(k, false)}
                       ondragstart={(e) => commencerGlisse(k, e)} onresize={(axe, e, el) => commencerPoignee(k, axe, e, el)}
                       onresetheight={() => hauteurAuto(k)}>
              {#if k === "resume"}
                <HomeResume onajouter={addMusic} peutAjouter={isAdmin} {libraryId} ancreRecents={montrerRecents}
                            totalTitres={data.stats?.total_tracks ?? data.library?.total_tracks ?? 0} />
              {:else if k === "for_you" || k === "custom_mixes" || k === "decades"}
                <HomeMixes bloc={k} {libraryId} genres={data.mixGenres} albums={data.albums} hires={data.stats?.quality_hires ?? 0} />
              {:else if k === "playlists"}
                <HomePlaylists couvertures={data.playlistCovers} />
              {:else if k === "genres"}
                <HomeGenres {libraryId} genres={data.genres} />
              {:else if k === "recently_added"}
                <HomeRecentlyAdded {libraryId} albums={data.albums} />
              {:else if $recent.length > 0}
                <!-- La section vers laquelle mène « Tout voir » du hero. -->
                <HomeRecents />
              {/if}
            </HomeBlock>
          {:else}
            <div data-home-free={c.after} style="grid-column: span {c.span} / span {c.span};"
                 class="min-h-24 flex items-center justify-center p-4 rounded-[22px] border-2 text-center text-[12.5px] font-semibold transition-colors
                        {cible?.kind === 'free' && cible.after === c.after ? 'border-accent-500 text-accent-600 dark:text-accent-400' : 'border-(--rg-bd2) text-(--rg-mu)'}">
              <span class="flex flex-col items-center gap-1.5 max-w-60">
                <Icon icon="material-symbols:add-rounded" width="20" />
                {$t("home.free_space")}
              </span>
            </div>
          {/if}
        {/each}
      </div>
    {/if}
  </div>
</div>

{#if glisse}
  <!-- Le bloc qui suit le pointeur -->
  <div class="fixed z-[9999] pointer-events-none h-8 flex items-center gap-1.5 pl-1.5 pr-3 rounded-full text-[12px] font-bold whitespace-nowrap
              bg-(--rg-carte) border border-accent-500 text-(--rg-tx) shadow-[0_12px_30px_rgba(0,0,0,0.25)]"
       style="left: {glisse.x + 12}px; top: {glisse.y - 16}px;">
    <Icon icon="material-symbols:drag-indicator" width="17" class="text-(--rg-mu)" />
    {label(glisse.key)}
  </div>
{/if}
