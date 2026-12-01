<script lang="ts">
    // Minuteur de veille de la barre du haut (repris de la 0.4) : 15 à 60 min,
    // fin du morceau, ou une durée au choix. Le lecteur (player.sleep) fait le reste.
    import Icon from "@iconify/svelte";
    import { scale } from "svelte/transition";

    import { t } from "$lib/i18n/i18n";
    import { player } from "$lib/stores/player/player.store";
    import { minutesSeconds } from "$lib/utils/audioChain";
    import { motion } from "$lib/utils/motion";
    import { closeOnOutside } from "$lib/utils/portal";

    let open = $state(false);
    let anchorEl: HTMLElement | null = $state(null);
    let customMin = $state(20);

    // Le décompte avance chaque seconde tant qu'un minuteur court
    let now = $state(Date.now());
    $effect(() => {
        if (typeof $player.sleepAt !== "number") return;
        const timer = setInterval(() => (now = Date.now()), 1000);
        return () => clearInterval(timer);
    });

    const mode = $derived($player.sleepAt === null ? "off" : $player.sleepAt === "track" ? "end-of-track" : "duration");
    const active = $derived(mode !== "off");
    const remaining = $derived(typeof $player.sleepAt === "number" ? Math.max(0, ($player.sleepAt - now) / 1000) : 0);
    const remainingLabel = $derived(minutesSeconds(remaining));

    const durations = [15, 30, 45, 60];

    function pick(minutes: number | "track" | null) {
        player.sleep(minutes);
        open = false;
    }

    function pickCustom() {
        pick(Math.max(1, Math.min(600, Math.round(customMin))));
    }

    $effect(() => {
        if (!open) return;
        return closeOnOutside(() => [anchorEl], () => (open = false));
    });

    const titre = $derived(
        mode === "duration" ? $t("sleep.remaining").replace("{time}", remainingLabel) : mode === "end-of-track" ? $t("sleep.until_end") : $t("sleep.title"),
    );
</script>

<div class="relative" bind:this={anchorEl}>
    <button
        type="button"
        class="flex items-center justify-center rounded-full cursor-pointer transition-all duration-150 h-8
               {active
                 ? 'text-emerald-600 dark:text-emerald-400 hover:text-emerald-500 gap-1 px-2'
                 : 'w-8 text-[#5e625d] dark:text-neutral-400 hover:text-[#1a1c1a] dark:hover:text-neutral-200 hover:bg-[#e5e1d8] dark:hover:bg-white/8'}"
        onclick={() => (open = !open)}
        aria-label={$t("sleep.title")}
        aria-expanded={open}
        title={titre}
    >
        <Icon icon="tabler:alarm-snooze" width="20" height="20" />
        {#if mode === "duration"}
            <span class="text-[11px] font-semibold tabular-nums">{remainingLabel}</span>
        {:else if mode === "end-of-track"}
            <Icon icon="lucide:flag" width="11" height="11" />
        {/if}
    </button>

    {#if open}
        <div
            class="sb-menu absolute top-11 right-0 z-50 w-64 overflow-hidden rounded-2xl border border-neutral-200/80 dark:border-white/10
                   bg-white/98 dark:bg-neutral-900/98 backdrop-blur-2xl shadow-2xl shadow-black/40"
            transition:scale={{ duration: motion(120), start: 0.97 }}
        >
            <div class="flex items-center gap-2.5 px-4 pt-3.5 pb-3 border-b border-neutral-100 dark:border-white/5 bg-linear-to-b from-emerald-500/5 to-transparent">
                <div class="flex items-center justify-center w-8 h-8 rounded-lg bg-emerald-500/12 text-emerald-500 dark:text-emerald-400">
                    <Icon icon="tabler:alarm-snooze" width="17" />
                </div>
                <div class="min-w-0">
                    <p class="text-[13px] font-semibold text-neutral-800 dark:text-neutral-100 leading-tight">{$t("sleep.title")}</p>
                    {#if active}
                        <p class="text-[10px] text-emerald-600 dark:text-emerald-400 leading-tight mt-0.5">{titre}</p>
                    {:else}
                        <p class="text-[10px] text-neutral-500 dark:text-neutral-400 leading-tight mt-0.5">{$t("sleep.subtitle")}</p>
                    {/if}
                </div>
            </div>

            <div class="p-2.5">
                <div class="grid grid-cols-2 gap-1.5">
                    {#each durations as d (d)}
                        {@const sel = mode === "duration" && Math.round(remaining / 60) === d}
                        <button
                            type="button"
                            class="flex items-center justify-center gap-1.5 px-2 py-2.5 rounded-xl text-sm font-medium cursor-pointer border transition-all
                                   {sel
                                     ? 'bg-emerald-500/12 border-emerald-500/30 text-emerald-600 dark:text-emerald-400'
                                     : 'bg-neutral-50 dark:bg-white/3 border-neutral-200/60 dark:border-white/6 text-neutral-700 dark:text-neutral-300 hover:border-emerald-500/25 hover:bg-emerald-500/5'}"
                            onclick={() => pick(d)}
                        >
                            <Icon icon="lucide:clock" width="13" class={sel ? "text-emerald-500" : "text-neutral-400 dark:text-neutral-500"} />
                            {d}
                            <span class="text-[10px] opacity-60">min</span>
                        </button>
                    {/each}
                </div>

                <button
                    type="button"
                    class="mt-1.5 w-full flex items-center gap-2.5 px-3 py-2.5 rounded-xl text-sm font-medium cursor-pointer border transition-all
                           {mode === 'end-of-track'
                             ? 'bg-emerald-500/12 border-emerald-500/30 text-emerald-600 dark:text-emerald-400'
                             : 'bg-neutral-50 dark:bg-white/3 border-neutral-200/60 dark:border-white/6 text-neutral-700 dark:text-neutral-300 hover:border-emerald-500/25 hover:bg-emerald-500/5'}"
                    onclick={() => pick("track")}
                >
                    <Icon icon="lucide:flag" width="14" class={mode === "end-of-track" ? "text-emerald-500" : "text-neutral-400 dark:text-neutral-500"} />
                    {$t("sleep.end_of_track")}
                    {#if mode === "end-of-track"}<Icon icon="lucide:check" width="15" class="ml-auto text-emerald-500" />{/if}
                </button>

                <!-- Personnalisé : la boîte entière s'allume au focus -->
                <div class="mt-1.5 flex items-center gap-2 px-3 py-2 rounded-xl bg-neutral-50 dark:bg-white/3 border border-neutral-200/60 dark:border-white/6
                            transition-[border-color,box-shadow] focus-within:border-emerald-500/60 focus-within:shadow-[0_0_0_4px_rgba(34,197,94,0.14)]">
                    <Icon icon="lucide:sliders-horizontal" width="13" class="text-neutral-400 dark:text-neutral-500 shrink-0" />
                    <input
                        type="number"
                        min="1"
                        max="600"
                        bind:value={customMin}
                        onkeydown={(e) => e.key === "Enter" && pickCustom()}
                        class="w-12 p-0 border-0 bg-transparent text-sm tabular-nums text-neutral-800 dark:text-neutral-200 focus:outline-none focus:ring-0"
                        aria-label={$t("sleep.custom")}
                    />
                    <span class="text-[11px] text-neutral-400">min</span>
                    <button type="button" class="ml-auto px-3 py-1 rounded-lg text-[11px] font-semibold cursor-pointer bg-emerald-500 text-white hover:bg-emerald-600 transition-colors"
                            onclick={pickCustom}>
                        {$t("sleep.set")}
                    </button>
                </div>

                {#if active}
                    <button type="button" class="mt-1.5 w-full flex items-center justify-center gap-1.5 px-3 py-2 rounded-xl text-[12px] font-medium cursor-pointer text-red-500 hover:bg-red-500/10 transition-colors"
                            onclick={() => pick(null)}>
                        <Icon icon="lucide:x" width="13" />
                        {$t("sleep.cancel")}
                    </button>
                {/if}
            </div>
        </div>
    {/if}
</div>
