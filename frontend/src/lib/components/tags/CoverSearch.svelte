<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import Icon from "@iconify/svelte";
    import { untrack } from "svelte";

    import { sendJson } from "$lib/api/json";

    // Recherche de pochettes sur Deezer ; un clic choisit la grande version.
    let { query, onpick }: { query: string; onpick: (url: string) => void } = $props();

    type Hit = { title: string; artist: string; cover_small: string; cover_xl: string };

    let text = $state(untrack(() => query));
    let hits = $state<Hit[]>([]);
    let loading = $state(false);

    async function search(event?: SubmitEvent) {
        event?.preventDefault();
        if (!text.trim()) return;
        loading = true;
        const { result } = await sendJson<Hit[]>(`/api/covers/deezer?q=${encodeURIComponent(text.trim())}&limit=12`);
        hits = result?.data ?? [];
        loading = false;
    }

    $effect(() => {
        untrack(() => search());
    });
</script>

<div class="flex flex-col gap-3 p-3 rounded-xl border border-neutral-200/60 dark:border-neutral-800/60">
    <form class="flex gap-2" onsubmit={search}>
        <input bind:value={text} class="flex-1 px-3 py-1.5 text-sm rounded-lg bg-neutral-100 dark:bg-neutral-800 outline-none" placeholder={$t("ui.artiste_album")} />
        <button type="submit" class="px-3 rounded-lg text-xs font-medium bg-emerald-500/10 text-emerald-600 cursor-pointer" title={$t("search.label")} aria-label={$t("search.label")}>
            <Icon icon={loading ? "lucide:loader-circle" : "lucide:search"} width={14} class={loading ? "animate-spin" : ""} />
        </button>
    </form>
    <div class="grid grid-cols-4 sm:grid-cols-6 gap-2">
        {#each hits as hit (hit.cover_xl)}
            <button type="button" title="{hit.artist} — {hit.title}" onclick={() => onpick(hit.cover_xl)} class="aspect-square rounded-lg overflow-hidden cursor-pointer hover:ring-2 hover:ring-emerald-500">
                <img src={hit.cover_small} alt={hit.title} class="w-full h-full object-cover" loading="lazy" />
            </button>
        {:else}
            {#if !loading}<p class="col-span-full text-xs text-neutral-500">{$t("ui.aucune_pochette_trouvee")}</p>{/if}
        {/each}
    </div>
</div>
