<script lang="ts">
  // Les actions d'une émission (carte de l'annuaire ou abonnement), au « … » ou au clic droit (0.4).
  import Icon from "@iconify/svelte";
  import ContextMenuShell from "$lib/components/ui/contextmenu/ContextMenuShell.svelte";
  import { goto } from "$app/navigation";
  import { t } from "$lib/i18n/i18n";
  import { podcastStore } from "$lib/stores/podcast/podcast.store";
  import { podcastPreview } from "$lib/stores/podcast/podcastPreview.store";
  import { toasts } from "$lib/stores/ui/popin/toast/toast.store";
  import type { DirectoryPodcast } from "$lib/types/response/online";

  let { x, y, top = y, podcast, onclose }: {
    x: number;
    y: number;
    /** Bord haut de l'ancre : le menu s'ouvre au-dessus quand la place manque en bas. */
    top?: number;
    podcast: DirectoryPodcast;
    onclose: () => void;
  } = $props();

  const suivi = $derived($podcastStore.podcasts.find((p) => p.feed_url === podcast.feed_url) ?? null);
  let confirmer = $state(false);

  function preview() {
    onclose();
    podcastPreview.set(podcast);
  }

  function open() {
    onclose();
    if (suivi) goto(`/podcasts/${suivi.id}`);
  }

  async function follow() {
    onclose();
    try {
      const p = await podcastStore.follow(podcast.feed_url);
      toasts.push({ type: "success", title: $t("podcasts.followed").replace("{title}", p.title) });
    } catch (err) {
      toasts.push({ type: "error", title: $t("podcasts.error_follow"), message: (err as Error).message });
    }
  }

  async function togglePinned() {
    onclose();
    if (!suivi) return;
    try {
      await podcastStore.setPinned(suivi.id, !suivi.pinned);
    } catch (err) {
      toasts.push({ type: "error", title: $t("notify.error"), message: (err as Error).message });
    }
  }

  // Deux temps : le premier clic demande confirmation.
  async function unfollow() {
    if (!confirmer) {
      confirmer = true;
      return;
    }
    onclose();
    if (!suivi) return;
    try {
      await podcastStore.unfollow(suivi.id);
    } catch (err) {
      toasts.push({ type: "error", title: $t("notify.error"), message: (err as Error).message });
    }
  }

  const ligne = "w-full flex items-center gap-2.5 px-3.5 py-2 text-sm text-left cursor-pointer transition-colors text-(--rg-tx) hover:bg-(--rg-s2) dark:hover:bg-[#252b28]";
</script>

<ContextMenuShell {x} {y} {top} largeur={230} enLigne class="w-57.5" {onclose}>
    <button type="button" role="menuitem" class={ligne} onclick={preview}>
      <Icon icon="material-symbols:visibility-outline-rounded" width="17" class="opacity-60" />
      {$t("podcasts.quick_preview")}
    </button>

    {#if suivi}
      <button type="button" role="menuitem" class={ligne} onclick={open}>
        <Icon icon="material-symbols:arrow-forward-rounded" width="17" class="opacity-60" />
        {$t("podcasts.open")}
      </button>
      <button type="button" role="menuitem" class={ligne} onclick={togglePinned}>
        <Icon icon={suivi.pinned ? "material-symbols:star-rounded" : "material-symbols:star-outline-rounded"} width="17"
              class={suivi.pinned ? "text-amber-500 dark:text-amber-300" : "opacity-60"} />
        {suivi.pinned ? $t("podcasts.unfavorite") : $t("podcasts.favorite")}
      </button>
      <div class="h-px mx-2 my-1 bg-(--rg-bd) dark:bg-white/8"></div>
      <button type="button" role="menuitem" class="{ligne} text-red-600! dark:text-red-400! hover:bg-red-500/10!" onclick={unfollow}>
        <Icon icon="material-symbols:do-not-disturb-on-outline-rounded" width="17" class="opacity-70" />
        {confirmer ? $t("podcasts.unsubscribe_sure") : $t("podcasts.unsubscribe")}
      </button>
    {:else}
      <button type="button" role="menuitem" class="{ligne} hover:text-violet-600 dark:hover:text-violet-300" onclick={follow}>
        <Icon icon="material-symbols:add-rounded" width="17" class="opacity-60" />
        {$t("podcasts.follow")}
      </button>
    {/if}
</ContextMenuShell>
