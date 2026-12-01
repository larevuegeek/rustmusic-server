<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import Icon from "@iconify/svelte";

    // Étapes de l'assistant, en bas de la carte. On ne revient que sur une
    // étape déjà déverrouillée : avancer passe par la validation de l'étape.
    type Step = { label: string; description: string };

    let {
        steps,
        current,
        maxReached,
        onselect,
    }: { steps: Step[]; current: number; maxReached: number; onselect: (step: number) => void } = $props();
</script>

<nav
    aria-label={$t("server.install_steps")}
    class="border-t border-neutral-200/80 dark:border-white/10 bg-neutral-50/80 dark:bg-black/35 px-4 md:px-7 pb-3 md:pb-4"
>
    <ol class="grid grid-cols-4 gap-x-3 md:gap-x-4">
        {#each steps as step, i}
            {@const isCurrent = i === current}
            {@const isDone = i < current}
            {@const isClickable = i <= maxReached && !isCurrent}

            <li
                aria-current={isCurrent ? "step" : undefined}
                class="-mt-px border-t-3
                       {isCurrent
                         ? 'border-green-500 bg-linear-to-b from-green-500/15 to-transparent to-70%'
                         : isDone
                           ? 'border-green-500/55'
                           : 'border-neutral-200 dark:border-white/10'}"
            >
                <button
                    type="button"
                    disabled={!isClickable}
                    onclick={() => onselect(i)}
                    class="w-full flex items-center gap-3 pt-4 pb-2 px-2 md:px-3 text-left
                           {isClickable ? 'cursor-pointer hover:opacity-80' : 'cursor-default'}"
                >
                    <span
                        class="font-display text-2xl font-bold tracking-tighter tabular-nums
                               {isCurrent
                                 ? 'text-green-500 dark:text-green-400'
                                 : isDone
                                   ? 'text-green-500'
                                   : 'text-neutral-400 dark:text-[#8F9893]'}"
                    >
                        {String(i + 1).padStart(2, "0")}
                    </span>

                    <span class="hidden md:flex flex-col gap-0.5 min-w-0 grow">
                        <span
                            class="flex items-center gap-1.5 text-sm font-semibold min-w-0
                                   {isCurrent ? 'text-neutral-800 dark:text-neutral-50' : 'text-neutral-600 dark:text-[#D5DBD7]'}"
                        >
                            <span class="truncate">{step.label}</span>
                            {#if isDone}
                                <span role="img" aria-label={$t("server.install_step_done")} class="shrink-0 text-green-500">
                                    <Icon icon="lucide:check" width={15} />
                                </span>
                            {/if}
                        </span>
                        <span
                            class="text-xs truncate
                                   {isCurrent ? 'text-neutral-500 dark:text-[#B3BBB6]' : 'text-neutral-400 dark:text-[#8F9893]'}"
                        >
                            {step.description}
                        </span>
                    </span>

                    {#if isCurrent}
                        <span aria-hidden="true" class="hidden xl:flex shrink-0 items-center gap-0.75 h-5">
                            <span class="install-bar w-0.75 h-3 rounded-sm bg-green-400" style="animation-delay: -0.2s"></span>
                            <span class="install-bar w-0.75 h-5 rounded-sm bg-green-400" style="animation-delay: -0.7s"></span>
                            <span class="install-bar w-0.75 h-3.75 rounded-sm bg-green-400" style="animation-delay: -0.45s"></span>
                        </span>
                    {/if}
                </button>
            </li>
        {/each}
    </ol>
</nav>
