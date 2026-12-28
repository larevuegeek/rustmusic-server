<script lang="ts">
    // Menu des paroles : le décalage qui compense le retard de l'appareil qui joue.
    import Icon from "@iconify/svelte";

    import { t } from "#lib/i18n/i18n.ts";
    import { lyricsOffset } from "#lib/stores/player/lyricsOffset.store.ts";
    import { OFFSET_MAX, OFFSET_STEP } from "#lib/utils/lyricsOffset.ts";

    const ms = $derived($lyricsOffset);
    const label = $derived(ms === 0 ? $t("lyrics.offset_none") : $t(ms > 0 ? "lyrics.offset_later" : "lyrics.offset_sooner").replace("{n}", String(Math.abs(ms))));

    const step = "w-7 h-7 shrink-0 flex items-center justify-center rounded-lg cursor-pointer transition-colors bg-(--rg-s2) dark:bg-white/8 text-(--rg-tx) hover:bg-(--rg-bd) dark:hover:bg-white/14 disabled:opacity-40 disabled:cursor-default";
</script>

<div class="px-3.5 pt-1.5 pb-2.5 flex flex-col gap-2">
    <div class="h-5 flex items-center justify-between gap-2 text-[12px] font-semibold">
        <span class="text-(--rg-mu)" title={$t("lyrics.offset_hint")}>{$t("lyrics.offset")}</span>
        {#if ms !== 0}
            <button type="button" class="flex items-center gap-1 cursor-pointer text-(--rg-gtx) hover:underline underline-offset-3" onclick={() => lyricsOffset.set(0)}>
                <Icon icon="lucide:rotate-ccw" width="11" />{$t("lyrics.offset_reset")}
            </button>
        {/if}
    </div>
    <div class="flex items-center gap-2.5">
        <button type="button" class={step} aria-label={$t("lyrics.offset_minus")} title={$t("lyrics.offset_minus")} disabled={ms <= -OFFSET_MAX} onclick={() => lyricsOffset.set(ms - OFFSET_STEP)}>
            <Icon icon="lucide:minus" width="13" />
        </button>
        <input type="range" min={-OFFSET_MAX} max={OFFSET_MAX} step={OFFSET_STEP} value={ms} aria-label={$t("lyrics.offset")} aria-valuetext={label}
               oninput={(e) => lyricsOffset.set(Number(e.currentTarget.value))} class="flex-1 min-w-0 h-1 cursor-pointer accent-(--rg-g)" />
        <button type="button" class={step} aria-label={$t("lyrics.offset_plus")} title={$t("lyrics.offset_plus")} disabled={ms >= OFFSET_MAX} onclick={() => lyricsOffset.set(ms + OFFSET_STEP)}>
            <Icon icon="lucide:plus" width="13" />
        </button>
    </div>
    <div class="flex items-baseline justify-between gap-2 text-[12px]">
        <span class="font-semibold tabular-nums text-(--rg-tx)">{label}</span>
        <span class="truncate text-(--rg-mu)">{$t("lyrics.offset_device")}</span>
    </div>
</div>
<div class="h-px mx-3 mb-1 bg-(--rg-bd) dark:bg-white/8"></div>
