<script lang="ts">
  // Les actions d'un album ou d'un artiste (0.4) : lire, ouvrir, épingler ; pour un artiste,
  // son portrait et, nom douteux (« A, B »), la vérification des artistes multiples.
  import Icon from "@iconify/svelte";
  import ContextMenuShell from "#lib/components/ui/contextmenu/ContextMenuShell.svelte";
  import { page } from "$app/state";
  import { goto, refreshAll } from "$app/navigation";
  import { t } from "#lib/i18n/i18n.ts";
  import { sendJson } from "#lib/api/json.ts";
  import { playAlbumMix, playArtistMix } from "#lib/actions/mix/RelatedMixAction.ts";
  import { groupTracks } from "#lib/utils/selectionGroups.ts";
  import { player } from "#lib/stores/player/player.store.ts";
  import { pinsStore, isPinned, type PinKind } from "#lib/stores/library/pins.store.ts";
  import { popinStore } from "#lib/stores/ui/popin/popin.store.ts";
  import { toasts } from "#lib/stores/ui/popin/toast/toast.store.ts";
  import { artistCheck } from "#lib/stores/library/artistCheck.store.ts";
  import ArtistPortraitPopin from "#lib/components/library/common/popin/ArtistPortraitPopin.svelte";

  // `portrait` (artiste) : celui affiché, repris en grand dans la fenêtre du portrait.
  let { kind, id, title, libraryId, x, y, onclose, portrait = null }: {
    kind: PinKind;
    id: string;
    title: string;
    libraryId: number;
    x: number;
    y: number;
    onclose: () => void;
    portrait?: string | null;
  } = $props();

  // Les portraits sont communs à tout le serveur : leur changement est réservé aux administrateurs
  const isAdmin = $derived(page.data.me?.user.role === "admin");
  const epingle = $derived(isPinned($pinsStore, kind, id));
  const lien = $derived(`/library/${libraryId}/${kind === "album" ? "albums" : "artists"}/${id}`);

  // La barre latérale ne charge pas les épingles de ce store : on les lit à l'ouverture.
  $effect(() => {
    if ($pinsStore.libraryId !== libraryId) void pinsStore.load(libraryId);
  });

  // Tout est lu avant `onclose()` : les props peuvent venir d'un état que la fermeture remet à `null`.
  function snapshot() {
    return { kind, id, title, libraryId, epingle, lien, portrait };
  }

  async function play() {
    const m = snapshot();
    onclose();
    const pistes = await groupTracks(m.kind === "album" ? "album" : "artist", m.libraryId, m.id);
    if (pistes.length) player.playList(pistes, 0, m.libraryId);
  }

  function startMix() {
    const m = snapshot();
    onclose();
    void (m.kind === "album" ? playAlbumMix : playArtistMix)(m.libraryId, m.id, m.title);
  }

  // Portrait : la fenêtre dédiée (actuel, fichier, recherche Deezer et Wikipédia).
  function openPortrait() {
    const m = snapshot();
    onclose();
    popinStore.open($t("portrait.title"), ArtistPortraitPopin, { artistId: m.id, name: m.title, portrait: m.portrait, onchange: () => refreshAll() },
      { size: "xl", flush: true, icon: "material-symbols:account-box-outline-rounded" });
  }

  function openItem() {
    const m = snapshot();
    onclose();
    goto(m.lien);
  }

  async function togglePin() {
    const m = snapshot();
    onclose();
    const ok = await pinsStore.setPinned(m.kind, m.libraryId, m.id, !m.epingle);
    toasts.push(ok
      ? { type: "success", title: m.title, message: $t(m.epingle ? "sidebar.unpinned" : "sidebar.pinned") }
      : { type: "error", title: $t("notify.error"), message: $t("msg.action_non_autorisee") });
  }

  // Artiste au nom douteux : proposer la vérification (MusicBrainz) pour lui seul.
  let douteux = $state(false);
  $effect(() => {
    if (kind !== "artist" || !isAdmin) return;
    let perime = false;
    sendJson<boolean>(`/api/libraries/artists/doubtful?name=${encodeURIComponent(title)}`).then(({ result }) => {
      if (!perime) douteux = result?.data === true;
    });
    return () => { perime = true; };
  });

  /** Comme la 0.4 : la fenêtre de bilan s'ouvre sur ce seul nom, puis montre sa décision. */
  function checkArtist() {
    const nom = title;
    onclose();
    void artistCheck.checkOne(nom);
  }

  const ligne = "w-full flex items-center gap-2.5 px-3.5 py-2 text-sm text-left cursor-pointer transition-colors text-(--rg-tx) hover:bg-(--rg-s2) dark:hover:bg-[#252b28]";
</script>

<ContextMenuShell {x} {y} largeur={232} class="w-58" {onclose}>
  <p class="px-3.5 pt-1 pb-1.5 text-[10px] uppercase tracking-widest text-(--rg-mu) truncate">{title}</p>

  <button class="w-full flex items-center gap-2.5 px-3.5 py-2 text-sm text-left cursor-pointer transition-colors text-(--rg-tx) hover:bg-green-500/15 hover:text-(--rg-gtx)" onclick={play}>
    <Icon icon="lucide:play" width="14" class="opacity-60" />
    {$t("sidebar.play")}
  </button>

  <button class={ligne} onclick={startMix}>
    <Icon icon="lucide:wand-sparkles" width="14" class="opacity-60" />
    {$t("mix_view.start")}
  </button>

  <button class={ligne} onclick={openItem}>
    <Icon icon="lucide:arrow-up-right" width="14" class="opacity-60" />
    {$t("sidebar.open")}
  </button>

  <div class="h-px mx-2 my-1 bg-(--rg-bd) dark:bg-white/8"></div>

  <button class={ligne} onclick={togglePin}>
    <Icon icon={epingle ? "material-symbols:keep-off-outline-rounded" : "material-symbols:keep-outline-rounded"} width="15" class="opacity-60" />
    {$t(epingle ? "sidebar.unpin" : "sidebar.pin")}
  </button>

  {#if kind === "artist" && isAdmin}
    <div class="h-px mx-2 my-1 bg-(--rg-bd) dark:bg-white/8"></div>
    <button class={ligne} onclick={openPortrait}>
      <Icon icon="material-symbols:add-photo-alternate-outline-rounded" width="15" class="opacity-60" />
      {$t("menu.change_portrait")}
    </button>
  {/if}

  {#if douteux}
    <!-- « A, B » ou « A/B » : un groupe, ou plusieurs artistes ? -->
    <div class="h-px mx-2 my-1 bg-(--rg-bd) dark:bg-white/8"></div>
    <button class={ligne} onclick={checkArtist}>
      <Icon icon="material-symbols:group-search-rounded" width="15" class="opacity-60" />
      {$t("artist_split.menu")}
    </button>
  {/if}
</ContextMenuShell>
