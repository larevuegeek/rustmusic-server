<script lang="ts">
    // Menu d'un titre à venir : le déplacer sans glisser (clavier compris) ou le retirer.
    import Icon from "@iconify/svelte";

    import ContextMenuShell from "#lib/components/ui/contextmenu/ContextMenuShell.svelte";
    import { t } from "#lib/i18n/i18n.ts";
    import { player } from "#lib/stores/player/player.store.ts";

    let { index: opened, x, y, onclose }: { index: number; x: number; y: number; onclose: () => void } = $props();

    // Suit le titre, pas le rang : monter et descendre laissent le menu ouvert.
    let index = $state(opened);
    const track = $player.queue[opened];
    const first = $derived($player.index + 1);
    const last = $derived($player.queue.length - 1);
    $effect(() => {
        if ($player.queue[index] !== track || index < first) onclose();
    });

    function move(to: number) {
        const from = index;
        index = to;
        player.move(from, to);
    }

    const item = "w-full flex items-center gap-2.5 px-3.5 py-2 text-sm text-left cursor-pointer text-(--rg-tx) hover:bg-(--rg-s2) dark:hover:bg-[#252b28] transition-colors disabled:opacity-40 disabled:cursor-default";
</script>

<ContextMenuShell {x} {y} largeur={220} class="w-55" {onclose}>
    <p class="px-3.5 py-1.5 mb-1 text-[10px] uppercase tracking-widest text-(--rg-mu) truncate">{track?.title}</p>
    <button type="button" role="menuitem" class={item} disabled={index <= first} onclick={() => move(first)}>
        <Icon icon="lucide:list-start" width="14" class="opacity-60" />{$t("track_view.play_next")}
    </button>
    <button type="button" role="menuitem" class={item} disabled={index <= first} onclick={() => move(index - 1)}>
        <Icon icon="lucide:arrow-up" width="14" class="opacity-60" />{$t("sidebar.move_up")}
    </button>
    <button type="button" role="menuitem" class={item} disabled={index >= last} onclick={() => move(index + 1)}>
        <Icon icon="lucide:arrow-down" width="14" class="opacity-60" />{$t("sidebar.move_down")}
    </button>
    <div class="h-px mx-3 my-1 bg-(--rg-bd) dark:bg-white/8"></div>
    <button type="button" role="menuitem" class={item} onclick={() => { player.remove(index); onclose(); }}>
        <Icon icon="lucide:x" width="14" class="opacity-60" />{$t("queue_panel.remove")}
    </button>
</ContextMenuShell>
