<script lang="ts">
  // Général (0.4) : langue, lecture, intégration au système. Les réglages propres au
  // bureau (lancement au démarrage, zone de notification, scan au lancement) n'ont pas
  // de sens dans un onglet : ils ne sont pas repris.
  import { settingsStore, type SettingKey } from "$lib/stores/settings/settings.store";
  import { LANGUAGES, lang, setLang, t, type Lang } from "$lib/i18n/i18n";
  import OptionGroup from "$lib/components/ui/input/OptionGroup.svelte";
  import OptionItem from "$lib/components/ui/input/OptionItem.svelte";
  import SelectField from "$lib/components/ui/input/SelectField.svelte";
  import ToggleSwitch from "$lib/components/ui/input/ToggleSwitch.svelte";

  type Interrupteur = { cle: SettingKey; titre: string; desc: string; motsCles?: string };

  // Le « système » de la 0.4 devient ici le navigateur.
  const txt = (cle: string) => $t(`settings.${cle}`).replaceAll("{os}", $t("server.settings_browser"));

  // Part du morceau à écouter pour qu'il compte ; « auto » garde la règle d'origine.
  const seuils = $derived([
    { value: "auto", label: $t("settings.listen_threshold_auto") },
    ...["25", "50", "75", "80", "90"].map((n) => ({ value: n, label: $t("settings.listen_threshold_pct").replace("{n}", n) })),
  ]);

  // Qualité de l'écoute dans ce lecteur : sans perte, ou AAC pour économiser les données.
  const qualites = $derived([
    { value: "original", label: $t("server.stream_quality_original") },
    { value: "auto", label: $t("server.stream_quality_auto") },
    ...["256", "160", "96"].map((k) => ({ value: `aac_${k}`, label: $t("server.stream_quality_aac").replace("{k}", k) })),
  ]);

  // Fichiers écrits à côté du morceau par « Enregistrer les paroles ».
  const formatsParoles = $derived(["lrc", "lyricsfile", "both"].map((f) => ({ value: f, label: $t(`lyrics.format_${f}`) })));

  const groupes = $derived.by((): { titre: string; hint: string; items: Interrupteur[] }[] => [
    {
      titre: txt("group_startup"), hint: $t("server.settings_startup_hint"),
      items: [
        { cle: "play_on_start", titre: txt("play_on_start"), desc: $t("server.settings_play_on_start_desc"), motsCles: "lecture automatique autoplay" },
      ],
    },
    {
      titre: txt("group_playback"), hint: txt("group_playback_hint"),
      items: [
        { cle: "single_click_play", titre: txt("single_click_play"), desc: txt("single_click_play_desc") },
        { cle: "resume_playback", titre: txt("resume_playback"), desc: txt("resume_playback_desc") },
        { cle: "gapless", titre: txt("gapless"), desc: txt("gapless_desc"), motsCles: "gapless" },
        { cle: "prevent_sleep", titre: txt("prevent_sleep"), desc: $t("server.settings_prevent_sleep_desc"), motsCles: "veille sleep écran wake lock" },
      ],
    },
    {
      titre: txt("group_system"), hint: $t("server.settings_system_hint"),
      items: [
        { cle: "system_media_controls", titre: txt("system_media_controls"), desc: $t("server.settings_media_controls_desc"), motsCles: "media session touches multimédia" },
        { cle: "show_notifications", titre: txt("notifications"), desc: txt("notifications_desc") },
        { cle: "show_sleep_timer", titre: txt("show_sleep_timer"), desc: txt("show_sleep_timer_desc") },
        { cle: "show_whats_new_button", titre: txt("show_whats_new_button"), desc: txt("show_whats_new_button_desc"), motsCles: "nouveautés mégaphone annonces" },
        { cle: "show_theme_toggle", titre: txt("show_theme_toggle"), desc: txt("show_theme_toggle_desc"), motsCles: "thème clair sombre" },
      ],
    },
  ]);

  // Notifications : le navigateur demande la permission au premier « oui ».
  async function toggle(cle: SettingKey) {
    if (cle === "show_notifications" && $settingsStore.show_notifications !== "true" && typeof Notification !== "undefined") {
      if (Notification.permission === "default") await Notification.requestPermission().catch(() => "denied");
      if (Notification.permission === "denied") return;
    }
    void settingsStore.toggle(cle);
  }
</script>

<OptionGroup>
  <!-- La langue est retenue par ce navigateur : elle s'applique avant même la connexion. -->
  <OptionItem title={$t("settings.language")} desc={$t("server.settings_language_desc")} keywords="language langue">
    <SelectField
      value={$lang}
      options={LANGUAGES.map((l) => ({ value: l.code, label: l.name }))}
      label={$t("settings.language")}
      onchange={(v) => setLang(v as Lang)}
    />
  </OptionItem>
</OptionGroup>

{#each groupes as groupe, i (groupe.titre)}
  <OptionGroup foldKey="general-{i}" title={groupe.titre} hint={groupe.hint}>
    {#each groupe.items as item (item.cle)}
      <OptionItem title={item.titre} desc={item.desc} keywords={item.motsCles} onclick={() => toggle(item.cle)}>
        <ToggleSwitch checked={$settingsStore[item.cle] === "true"} label={item.titre} onclick={() => toggle(item.cle)} />
      </OptionItem>
    {/each}
    {#if i === 1}
      <!-- Lecture : à partir de quand un morceau compte comme écouté. -->
      <OptionItem title={$t("settings.listen_threshold")} desc={$t("settings.listen_threshold_desc")} keywords="écoute compteur pourcentage play count">
        <SelectField
          value={$settingsStore.listen_threshold}
          options={seuils}
          label={$t("settings.listen_threshold")}
          onchange={(v) => settingsStore.set("listen_threshold", v)}
        />
      </OptionItem>
      <!-- Économie de données : AAC (avec perte) plutôt que le fichier d'origine. -->
      <OptionItem title={$t("server.stream_quality")} desc={$t("server.stream_quality_desc")} keywords="qualité débit données mobile 4g aac économie data saver">
        <SelectField
          value={$settingsStore.stream_quality}
          options={qualites}
          label={$t("server.stream_quality")}
          onchange={(v) => settingsStore.set("stream_quality", v)}
        />
      </OptionItem>
    {/if}
  </OptionGroup>
{/each}

<!-- Paroles de LRCLIB enregistrées à côté du morceau : .lrc, .lyricsfile.yaml, ou les deux. -->
<OptionGroup foldKey="general-lyrics" title={$t("lyrics.settings_group")} hint={$t("lyrics.settings_group_hint")}>
  <OptionItem title={$t("lyrics.autosave")} desc={$t("lyrics.autosave_desc")} keywords="paroles lyrics lrc lrclib enregistrer save" onclick={() => settingsStore.toggle("lyrics_autosave")}>
    <ToggleSwitch checked={$settingsStore.lyrics_autosave === "true"} label={$t("lyrics.autosave")} onclick={() => settingsStore.toggle("lyrics_autosave")} />
  </OptionItem>
  <OptionItem title={$t("lyrics.save_format")} desc={$t("lyrics.save_format_desc")} keywords="paroles lyrics lrc lyricsfile yaml mot à mot word">
    <SelectField
      value={$settingsStore.lyrics_save_format}
      options={formatsParoles}
      label={$t("lyrics.save_format")}
      onchange={(v) => settingsStore.set("lyrics_save_format", v)}
    />
  </OptionItem>
  <OptionItem title={$t("lyrics.word_sync")} desc={$t("lyrics.word_sync_desc")} keywords="paroles lyrics karaoké mot à mot word sync" onclick={() => settingsStore.toggle("lyrics_word_sync")}>
    <ToggleSwitch checked={$settingsStore.lyrics_word_sync === "true"} label={$t("lyrics.word_sync")} onclick={() => settingsStore.toggle("lyrics_word_sync")} />
  </OptionItem>
</OptionGroup>
