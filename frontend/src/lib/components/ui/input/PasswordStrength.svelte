<script lang="ts">
    import { t } from "$lib/i18n/i18n";
    import Icon from "@iconify/svelte";

    let {
        password = "",
        showCriteria = false,
        class: className = "",
    }: {
        password?: string,
        showCriteria?: boolean,
        class?: string,
    } = $props();


    // ─── Critères évalués ───
    const criteria = $derived([
        { ok: password.length >= 8,                              label: $t("msg.8_caracteres_minimum") },
        { ok: /[a-z]/.test(password) && /[A-Z]/.test(password),  label: $t("msg.majuscules_et_minuscules") },
        { ok: /\d/.test(password),                               label: $t("msg.au_moins_un_chiffre") },
        { ok: /[^a-zA-Z0-9]/.test(password),                     label: $t("msg.un_caractere_special") },
    ]);

    const score = $derived(criteria.filter((c) => c.ok).length);

    // ─── Niveau affiché (libellé + couleurs) ───
    const levels = [
        { label: $t("msg.trop_faible"), text: "text-red-500",     bar: "bg-red-500" },
        { label: $t("msg.faible"),      text: "text-red-500",     bar: "bg-red-500" },
        { label: $t("msg.moyen"),       text: "text-amber-500",   bar: "bg-amber-500" },
        { label: "Bon",         text: "text-lime-500",    bar: "bg-lime-500" },
        { label: $t("msg.excellent"),   text: "text-emerald-500", bar: "bg-emerald-500" },
    ];

    const level = $derived(levels[score]);
</script>


{#if password.length > 0}

    <div class="flex flex-col gap-1.5 {className}">

        <!-- Jauge : 4 segments -->
        <div class="flex items-center gap-2">

            <div class="flex-1 flex gap-1">
                {#each { length: 4 }, i}
                    <div
                        class="flex-1 h-1 rounded-full
                               transition-colors duration-300

                               {i < score
                                 ? level.bar
                                 : 'bg-neutral-200 dark:bg-neutral-700/80'}"
                    ></div>
                {/each}
            </div>

            <span
                class="text-[11px] font-medium w-16 text-right
                       transition-colors duration-300
                       {level.text}"
            >
                {level.label}
            </span>

        </div>

        <!-- Détail des critères -->
        {#if showCriteria}
            <ul class="grid grid-cols-1 sm:grid-cols-2 gap-x-4 gap-y-1 mt-1">

                {#each criteria as criterion}
                    <li
                        class="flex items-center gap-1.5
                               text-[11px]
                               transition-colors duration-300

                               {criterion.ok
                                 ? 'text-emerald-600 dark:text-emerald-400'
                                 : 'text-neutral-400 dark:text-neutral-500'}"
                    >
                        <Icon
                            icon={criterion.ok ? "lucide:check-circle-2" : "lucide:circle"}
                            width={12}
                            class="shrink-0"
                        />

                        {criterion.label}
                    </li>
                {/each}

            </ul>
        {/if}

    </div>

{/if}
