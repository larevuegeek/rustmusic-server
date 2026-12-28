<script lang="ts">
  // Apparence (0.4) : thème, accent, contraste, barre latérale, listes, navigation de la
  // bibliothèque, mini-lecteur, effets. Les boutons de fenêtre et le mode de rendu
  // (bureau seulement) ne sont pas repris : le navigateur dessine sa propre fenêtre.
  import { tick } from "svelte";
  import Icon from "@iconify/svelte";
  import { afterNavigate } from "$app/navigation";
  import { rechercheReglages } from "#lib/stores/ui/settingsSearch.store.ts";
  import { settingsStore, type SettingKey } from "#lib/stores/settings/settings.store.ts";
  import { highContrast, theme } from "#lib/stores/ui/theme.store.ts";
  import { ecoMode, setEcoMode } from "#lib/stores/ui/ecoMode.store.ts";
  import { setStage, stageEnabled, stageFade, stageOnCover } from "#lib/stores/ui/nowPlayingStage.store.ts";
  import { t } from "#lib/i18n/i18n.ts";
  import OptionGroup from "#lib/components/ui/input/OptionGroup.svelte";
  import OptionItem from "#lib/components/ui/input/OptionItem.svelte";
  import OptionBlock from "#lib/components/ui/input/OptionBlock.svelte";
  import ChoiceCard from "#lib/components/ui/input/ChoiceCard.svelte";
  import SegmentedControl from "#lib/components/ui/input/SegmentedControl.svelte";
  import TogglePill from "#lib/components/ui/input/TogglePill.svelte";
  import ToggleSwitch from "#lib/components/ui/input/ToggleSwitch.svelte";
  import AccentPicker from "#lib/components/ui/input/AccentPicker.svelte";
  import ThemePreview from "#lib/components/settings/ThemePreview.svelte";
  import SidebarPreview from "#lib/components/settings/SidebarPreview.svelte";
  import TabOrder from "#lib/components/settings/TabOrder.svelte";
  import LibraryLayoutPreview from "#lib/components/settings/LibraryLayoutPreview.svelte";
  import { ONGLETS_CHOISISSABLES, readPlacement, type PlacementOnglets } from "#lib/config/libraryLayout.ts";
  import { BUTTON_ZONES, isButtonChecked, isButtonShown, toggleShown, type ButtonEntry, type ButtonZone } from "#lib/config/shownButtons.ts";
  import { shellSettings } from "#lib/stores/ui/shellSettings.store.ts";
  import { sidebarEmptyCollapsed } from "#lib/stores/ui/sidebar.store.ts";
  import { HISTORY_SIZES, historySize, parseHistory, serializeHistory } from "#lib/utils/searchHistory.ts";

  // `!== 'false'` : sans réglage en base, le défaut est « visible ».
  const visible = (cle: SettingKey) => $settingsStore[cle] !== "false";

  // ─── Recherches récentes : en garder moins retire les plus anciennes ; « Désactivé » les efface ───
  function tailleHistorique(v: string) {
    const n = Number(v);
    settingsStore.setMany({ search_history_size: v, search_history: n === 0 ? "[]" : serializeHistory(parseHistory($settingsStore.search_history).slice(0, n)) });
  }

  // ─── Thème : celui du serveur (system / light / dark / contrast) lu à la façon de la 0.4 ───
  const themes: { valeur: "auto" | "light" | "dark"; labelKey: string }[] = [
    { valeur: "auto", labelKey: "settings.theme_auto" },
    { valeur: "light", labelKey: "settings.theme_light" },
    { valeur: "dark", labelKey: "settings.theme_dark" },
  ];
  const themeActif = $derived($theme === "light" ? "light" : $theme === "dark" ? "dark" : "auto");
  const contrasteEleve = $derived($theme === "contrast" || $highContrast);

  function choisirTheme(valeur: "auto" | "light" | "dark") {
    // « Auto » garde le contraste élevé s'il était posé par le thème « contraste »
    theme.set(valeur === "auto" ? ($theme === "contrast" ? "contrast" : "system") : valeur);
  }

  /** Description d'un réglage que le mode économe coupe : le choix fait reste gardé. */
  const ecoDesc = $derived((key: string) => $t($ecoMode ? "settings.eco_mode_overrides" : key));

  // ─── Barre latérale ───
  const ouvrir = $derived($settingsStore.show_open_buttons === "true");
  const playlists = $derived(visible("show_sidebar_playlists"));
  const albums = $derived(visible("show_pinned_albums"));
  const artistes = $derived(visible("show_pinned_artists"));

  // ─── Listes automatiques ───
  const favoris = $derived(visible("show_favorites"));
  const listes = $derived([
    {
      titre: $t("playlist_page.liked_title"), icone: "material-symbols:favorite-rounded", teinte: 10,
      // Sans cœur, plus rien ne remplit la liste : elle suit le bouton favori.
      coupee: !favoris,
      emplacements: [{ cle: "show_liked_in_playlists" as const, label: $t("nav.playlists") }],
    },
    {
      titre: $t("playlist_page.recent_title"), icone: "material-symbols:history-rounded", teinte: 230,
      coupee: false,
      emplacements: [
        { cle: "show_recent_in_playlists" as const, label: $t("nav.playlists") },
        { cle: "show_recent_in_home" as const, label: $t("nav.home") },
      ],
    },
  ]);

  // ─── Boutons affichés (#61) ───
  // Chaque état de la barre latérale se règle à tout moment ; une mention signale l'état actuel.
  const etatBarre = $derived($shellSettings.sidebar_collapsed ? "collapsed" : "expanded");
  function toggleBouton(b: ButtonEntry) {
    const ecrire = toggleShown($settingsStore, b.cle);
    if (ecrire) settingsStore.set(...ecrire);
  }
  /** Masqué, le bouton de la barre latérale part dans la barre elle-même (#89). */
  function descZone(zone: ButtonZone): string | undefined {
    if (zone.titre === "settings.buttons_topbar" && !isButtonShown($settingsStore, "topbar_sidebar")) return $t("settings.button_sidebar_moved");
    // Rien à montrer : repliée, la barre disparaît.
    if (zone.etat === "collapsed" && $sidebarEmptyCollapsed) return $t("settings.buttons_collapsed_empty");
    return zone.etat === etatBarre ? $t("settings.buttons_current_state") : undefined;
  }
  /** Bulle d'une pastille : bouton imposé, contenu dans un bouton masqué, ou gardé quand la barre est repliée. */
  function bulle(b: ButtonEntry): string | undefined {
    if (b.locked) return $t(b.locked);
    if (b.within && !isButtonShown($settingsStore, b.within)) return $t("settings.button_within_hidden");
    return undefined;
  }

  // ─── Sections de la bibliothèque ───
  const placement = $derived(readPlacement($settingsStore.library_tabs_position));
  const placements: { valeur: PlacementOnglets; labelKey: string }[] = [
    { valeur: "sidebar", labelKey: "settings.library_nav_sidebar" },
    { valeur: "top", labelKey: "settings.library_nav_top" },
    { valeur: "both", labelKey: "settings.library_nav_both" },
  ];

  // « Organiser les onglets… » mène ici (#onglets) : la carte s'ouvre et vient à l'écran.
  let surOnglets = $state(false);
  afterNavigate(async ({ to }) => {
    surOnglets = to?.url.hash === "#onglets";
    if (!surOnglets) return;
    rechercheReglages.set("");
    await tick();
    requestAnimationFrame(() => document.getElementById("onglets")?.scrollIntoView({ block: "start" }));
  });
</script>

<!-- ─── Thème ─── -->
<OptionGroup foldKey="settings.theme" title={$t("settings.theme")} hint={$t("settings.theme_desc")}>
  <OptionBlock keywords="{$t('settings.theme')} {themes.map((th) => $t(th.labelKey)).join(' ')} theme" class="p-4">
    <div class="grid grid-cols-3 gap-3 max-sm:gap-2" role="radiogroup" aria-label={$t("settings.theme")}>
      {#each themes as th (th.valeur)}
        <ChoiceCard label={$t(th.labelKey)} selected={themeActif === th.valeur} onclick={() => choisirTheme(th.valeur)}>
          <ThemePreview mode={th.valeur} />
        </ChoiceCard>
      {/each}
    </div>
  </OptionBlock>
  <!-- Couleur d'accent : logo, boutons, sélections -->
  <OptionBlock keywords="{$t('settings.accent')} {$t('settings.accent_desc')} accent couleur color" class="px-5 py-4">
    <p class="text-[15px] font-semibold leading-[1.2] text-(--rg-tx)">{$t("settings.accent")}</p>
    <p class="mt-0.75 mb-3.5 text-[13px] leading-[1.25] text-(--rg-mu) text-pretty">{$t("settings.accent_desc")}</p>
    <AccentPicker value={$settingsStore.accent_color} onchange={(hex) => settingsStore.set("accent_color", hex)} />
  </OptionBlock>
  <OptionItem title={$t("settings.contrast")} desc={$t("settings.contrast_desc")} keywords="contrast">
    <SegmentedControl
      value={contrasteEleve ? "high" : "normal"}
      options={[
        { value: "normal", label: $t("settings.contrast_normal") },
        { value: "high", label: $t("settings.contrast_high") },
      ]}
      label={$t("settings.contrast")}
      onchange={(v) => theme.setContrast(v === "high")}
    />
  </OptionItem>
  <OptionItem
    title={$t("settings.eco_mode")}
    desc={$t("settings.eco_mode_desc")}
    keywords="eco économe effets flou animation fondu lent performance batterie"
    onclick={() => setEcoMode(!$ecoMode)}
  >
    <ToggleSwitch checked={$ecoMode} label={$t("settings.eco_mode")} onclick={() => setEcoMode(!$ecoMode)} />
  </OptionItem>
  <OptionItem
    title={$t("settings.help_bubbles")}
    desc={$t("settings.help_bubbles_desc")}
    keywords="aide help glossary dac dsd"
    onclick={() => settingsStore.toggle("show_help_bubbles")}
  >
    <ToggleSwitch
      checked={$settingsStore.show_help_bubbles !== "false"}
      label={$t("settings.help_bubbles")}
      onclick={() => settingsStore.toggle("show_help_bubbles")}
    />
  </OptionItem>
</OptionGroup>

<!-- ─── Barre latérale, avec son aperçu ─── -->
<OptionGroup foldKey="settings.sidebar_group" title={$t("settings.sidebar_group")} hint={$t("settings.sidebar_group_hint")}>
  <div class="grid grid-cols-[minmax(0,1fr)_200px] max-md:grid-cols-1">
    <div class="rg-lignes border-r border-(--rg-line) max-md:border-r-0">
      {#each [
        { cle: "show_sidebar_playlists" as const, titre: $t("settings.sidebar_playlists"), desc: $t("settings.sidebar_playlists_desc"), actif: playlists },
        { cle: "show_pinned_albums" as const, titre: $t("settings.pinned_albums"), desc: $t("settings.pinned_albums_desc"), actif: albums },
        { cle: "show_pinned_artists" as const, titre: $t("settings.pinned_artists"), desc: $t("settings.pinned_artists_desc"), actif: artistes },
      ] as ligne (ligne.cle)}
        <OptionItem title={ligne.titre} desc={ligne.desc} keywords="sidebar" onclick={() => settingsStore.toggle(ligne.cle)}>
          <ToggleSwitch checked={ligne.actif} label={ligne.titre} onclick={() => settingsStore.toggle(ligne.cle)} />
        </OptionItem>
      {/each}
    </div>
    <div class="max-md:hidden">
      <SidebarPreview {ouvrir} {playlists} {albums} {artistes} />
    </div>
  </div>
</OptionGroup>

<!-- ─── Listes et favoris ─── -->
<OptionGroup foldKey="settings.lists_group" title={$t("settings.lists_group")} hint={$t("settings.lists_group_hint")}>
  {#each listes as liste (liste.icone)}
    {@const masquee = liste.emplacements.every((e) => !visible(e.cle))}
    <OptionItem
      title={liste.titre}
      desc={liste.coupee ? $t("settings.liked_needs_favorites") : masquee ? $t("settings.builtin_playlists_hidden_note") : undefined}
      keywords={liste.emplacements.map((e) => e.label).join(" ")}
    >
      {#snippet lead()}
        <span class="w-8 h-8 shrink-0 rounded-lg flex items-center justify-center rg-icone-teinte" style:--h={liste.teinte}>
          <Icon icon={liste.icone} width="18" />
        </span>
      {/snippet}
      <div class="flex gap-1.5">
        {#each liste.emplacements as e (e.cle)}
          <TogglePill
            label={e.label}
            checked={visible(e.cle) && !liste.coupee}
            disabled={liste.coupee}
            onclick={() => settingsStore.toggle(e.cle)}
          />
        {/each}
      </div>
    </OptionItem>
  {/each}
  <OptionItem
    title={$t("settings.favorites")}
    desc={$t("settings.favorites_desc")}
    keywords="favoris coeur like heart"
    onclick={() => settingsStore.toggle("show_favorites")}
  >
    <ToggleSwitch checked={favoris} label={$t("settings.favorites")} onclick={() => settingsStore.toggle("show_favorites")} />
  </OptionItem>
</OptionGroup>

<!-- ─── Boutons affichés : une ligne par zone de l'écran, une pastille par bouton ─── -->
<OptionGroup foldKey="settings.buttons_group" title={$t("settings.buttons_group")} hint={$t("settings.buttons_group_hint")}>
  {#each BUTTON_ZONES as zone (zone.titre)}
    <OptionItem title={$t(zone.titre)} desc={descZone(zone)} empile
                keywords={zone.boutons.map((b) => $t(b.label)).join(" ")}>
      {#snippet lead()}
        <span class="w-8 h-8 shrink-0 rounded-lg flex items-center justify-center bg-(--rg-s2) text-(--rg-mu)">
          <Icon icon={zone.icone} width="18" />
        </span>
      {/snippet}
      <div class="contents">
        {#each zone.boutons as b (b.cle)}
          <TogglePill label={$t(b.label)} checked={isButtonChecked($settingsStore, b.cle)} title={bulle(b)}
                      disabled={!!b.locked || (!!b.within && !isButtonShown($settingsStore, b.within))}
                      onclick={() => toggleBouton(b)} />
        {/each}
      </div>
    </OptionItem>
    <!-- Alignement de la recherche, juste sous la barre du haut (#88). -->
    {#if zone.titre === "settings.buttons_topbar"}
      <OptionItem title={$t("settings.top_search_align")} desc={$t("settings.top_search_align_desc")} keywords="recherche search centrer center gauche left aligner align">
        <SegmentedControl
          value={$settingsStore.top_search_align === "left" ? "left" : "center"}
          options={[
            { value: "center", label: $t("settings.top_search_center"), icon: "lucide:align-center" },
            { value: "left", label: $t("settings.top_search_left"), icon: "lucide:align-left" },
          ]}
          label={$t("settings.top_search_align")}
          onchange={(v) => settingsStore.set("top_search_align", v)}
        />
      </OptionItem>
    {/if}
  {/each}
</OptionGroup>

<!-- ─── Navigation de la bibliothèque ─── -->
<OptionGroup id="onglets" open={surOnglets} foldKey="settings.library_nav" title={$t("settings.library_nav")} hint={$t("settings.library_nav_hint")}>
  <OptionBlock keywords="{$t('settings.library_nav')} {$t('settings.library_nav_hint')} {placements.map((p) => $t(p.labelKey)).join(' ')}" class="p-4">
    <div class="grid grid-cols-3 gap-3 max-sm:gap-2" role="radiogroup" aria-label={$t("settings.library_nav")}>
      {#each placements as p (p.valeur)}
        <ChoiceCard label={$t(p.labelKey)} selected={placement === p.valeur} onclick={() => settingsStore.set("library_tabs_position", p.valeur)}>
          <LibraryLayoutPreview placement={p.valeur} />
        </ChoiceCard>
      {/each}
    </div>
  </OptionBlock>
  <OptionBlock
    keywords="{$t('settings.tabs_order')} {$t('settings.tabs_order_note')} {ONGLETS_CHOISISSABLES.map((o) => $t(o.labelKey)).join(' ')}"
    class="px-5 py-4 leading-[1.2]"
  >
    <TabOrder />
  </OptionBlock>
</OptionGroup>

<!-- ─── Recherche : les éléments récemment ouverts, proposés quand le champ est vide ─── -->
<OptionGroup foldKey="settings.search_group" title={$t("settings.search_group")} hint={$t("settings.search_group_hint")}>
  <OptionItem title={$t("settings.search_history")} desc={$t("settings.search_history_desc")} keywords="recherche historique récentes recent search">
    <SegmentedControl
      value={String(historySize($settingsStore.search_history_size))}
      options={HISTORY_SIZES.map((n) => ({ value: String(n), label: n === 0 ? $t("settings.search_history_off") : String(n) }))}
      label={$t("settings.search_history")}
      onchange={tailleHistorique}
    />
  </OptionItem>
  {#if historySize($settingsStore.search_history_size) > 0}
    <OptionItem title={$t("settings.search_history_view")} desc={$t("settings.search_history_view_desc")} keywords="recherche historique liste vignettes">
      <SegmentedControl
        value={$settingsStore.search_history_view === "tiles" ? "tiles" : "list"}
        options={[
          { value: "list", label: $t("settings.search_view_list") },
          { value: "tiles", label: $t("settings.search_view_tiles") },
        ]}
        label={$t("settings.search_history_view")}
        onchange={(v) => settingsStore.set("search_history_view", v)}
      />
    </OptionItem>
  {/if}
</OptionGroup>

<!-- ─── Lecteur : le panneau « En cours » à côté de la file et des paroles ─── -->
<OptionGroup foldKey="settings.player_group" title={$t("settings.player_group")} hint={$t("settings.player_group_hint")}>
  <OptionItem title={$t("settings.now_playing_pane")} desc={$t("settings.now_playing_pane_desc")} keywords="en cours now playing file queue paroles lyrics flou blur">
    <SegmentedControl
      value={$stageEnabled ? "stage" : "blur"}
      options={[
        { value: "stage", label: $t("settings.now_playing_pane_stage") },
        { value: "blur", label: $t("settings.now_playing_pane_blur") },
      ]}
      label={$t("settings.now_playing_pane")}
      onchange={(v) => setStage(v === "stage")}
    />
  </OptionItem>
  <OptionItem title={$t("settings.now_playing_backdrop")} desc={ecoDesc("settings.now_playing_backdrop_desc")} disabled={$ecoMode} keywords="en cours now playing fond pochette cover flou blur transparence">
    <SegmentedControl
      value={$stageOnCover ? "cover" : "interface"}
      options={[
        { value: "interface", label: $t("settings.now_playing_backdrop_interface") },
        { value: "cover", label: $t("settings.now_playing_backdrop_cover") },
      ]}
      label={$t("settings.now_playing_backdrop")}
      onchange={(v) => settingsStore.set("now_playing_backdrop", v)}
    />
  </OptionItem>
  <OptionItem title={$t("settings.now_playing_motion")} desc={ecoDesc("settings.now_playing_motion_desc")} disabled={$ecoMode} keywords="en cours now playing animation volets fondu fade motion">
    <SegmentedControl
      value={$stageFade ? "fade" : "shutters"}
      options={[
        { value: "shutters", label: $t("settings.now_playing_motion_shutters") },
        { value: "fade", label: $t("settings.now_playing_motion_fade") },
      ]}
      label={$t("settings.now_playing_motion")}
      onchange={(v) => settingsStore.set("now_playing_motion", v)}
    />
  </OptionItem>
</OptionGroup>

<!-- ─── Mini-lecteur ─── -->
<OptionGroup foldKey="settings.mini_group" title={$t("settings.mini_group")} hint={$t("settings.mini_group_hint")}>
  <OptionItem title={$t("settings.mini_volume_layout")} desc={$t("settings.mini_volume_layout_desc")} keywords="mini volume">
    <SegmentedControl
      value={$settingsStore.mini_volume_layout === "horizontal" ? "horizontal" : "vertical"}
      options={[
        { value: "vertical", label: $t("settings.vertical") },
        { value: "horizontal", label: $t("settings.horizontal") },
      ]}
      label={$t("settings.mini_volume_layout")}
      onchange={(v) => settingsStore.set("mini_volume_layout", v)}
    />
  </OptionItem>
</OptionGroup>

<!-- ─── Options expert : à n'ajuster qu'en cas de lenteur ─── -->
<OptionGroup foldKey="settings.expert_group" title={$t("settings.expert_group")} hint={$t("settings.expert_group_hint")}>
  <OptionItem title={$t("settings.blurred_backgrounds")} desc={ecoDesc("settings.blurred_backgrounds_desc")} disabled={$ecoMode} keywords="flou blur pochette fond">
    <SegmentedControl
      value={$settingsStore.blurred_backgrounds === "live" ? "live" : "precomputed"}
      options={[
        { value: "precomputed", label: $t("settings.blurred_precomputed") },
        { value: "live", label: $t("settings.blurred_live") },
      ]}
      label={$t("settings.blurred_backgrounds")}
      onchange={(v) => settingsStore.set("blurred_backgrounds", v)}
    />
  </OptionItem>
</OptionGroup>
