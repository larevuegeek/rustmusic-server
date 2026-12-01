<script lang="ts">
    import { t } from "$lib/i18n/i18n";

    // En-tête d'une étape : accroche, « Étape n sur 4 », titre dont le dernier mot
    // passe en vert, et sa description.
    let {
        step,
        total,
        title,
        description,
    }: { step: number; total: number; title: string; description: string } = $props();

    const cut = $derived(title.lastIndexOf(" "));
    const lead = $derived(cut > 0 ? title.slice(0, cut + 1) : "");
    const highlight = $derived(cut > 0 ? title.slice(cut + 1) : title);
</script>

<div class="flex flex-col gap-3.5 short:gap-2.5">
    <div class="flex flex-wrap items-center gap-3 text-[11px] font-semibold uppercase tracking-[0.16em] text-green-600 dark:text-green-400">
        <span aria-hidden="true" class="w-7 h-0.5 rounded-sm bg-current"></span>
        {$t("server.install_kicker")}
        <span class="normal-case tracking-normal text-xs font-medium rounded-full px-2.5 py-1 border border-neutral-200 dark:border-white/14 text-neutral-600 dark:text-[#D5DBD7]">
            {$t("server.install_step_of", { step, total })}
        </span>
    </div>

    <h1 id="install-title" class="text-[clamp(30px,3vw,42px)] leading-[1.06] font-bold tracking-[-0.045em] text-balance">
        {lead}<span class="text-green-500 dark:text-green-400 [text-shadow:0_0_44px_rgb(0_201_80/0.55)]">{highlight}</span>
    </h1>

    <p class="max-w-155 short:hidden text-[15px] leading-relaxed text-pretty text-neutral-500 dark:text-[#B3BBB6]">
        {description}
    </p>
</div>
