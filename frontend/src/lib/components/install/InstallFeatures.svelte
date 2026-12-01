<script lang="ts">
    import { t } from "$lib/i18n/i18n";

    // Arguments mis en avant sur l'écran de bienvenue, chacun avec sa petite illustration
    // (radios et podcasts, coupés par défaut, n'y figurent pas)
    const features = $derived([
        { id: "dsd",    title: $t("server.install_dsd"),          description: $t("msg.lecture_bit_perfect_sans_conversion") },
        { id: "sacd",   title: $t("server.install_sacd"),         description: $t("msg.vos_couches_multicanales_prises_en_charg") },
        { id: "cast",   title: "DLNA & AirPlay",                  description: $t("msg.diffusez_sur_tous_vos_appareils") },
        { id: "lyrics", title: $t("msg.paroles_synchronisees"),   description: $t("msg.les_lyrics_defilent_en_temps_reel") },
    ]);
</script>

<div class="grid grid-cols-1 sm:grid-cols-2 pt-1 gap-2.5">
    {#each features as feature (feature.id)}
        <div
            class="flex items-center gap-3 p-2 pr-3 rounded-2xl border
                   border-neutral-200/80 dark:border-white/8 bg-neutral-50 dark:bg-white/3"
        >
            <!-- Petit écran : toujours sombre, quel que soit le thème -->
            <span
                aria-hidden="true"
                class="w-24 h-14 short:h-12 shrink-0 rounded-xl flex items-center justify-center overflow-hidden
                       bg-[#060707] border border-white/8 text-green-400 shadow-[inset_0_0_18px_rgb(0_201_80/0.12)]"
            >
                {#if feature.id === "dsd"}
                    <svg width="84" height="50" viewBox="0 0 84 50" fill="none" stroke-linecap="round" stroke-linejoin="round">
                        <path d="M8 25 C 16 7, 24 7, 32 25 S 48 43, 56 25 S 68 11, 74 21" stroke="currentColor" stroke-width="2.2" />
                        <circle class="install-led" cx="75" cy="22" r="3" fill="#FFFFFF" />
                    </svg>
                {:else if feature.id === "sacd"}
                    <svg width="84" height="50" viewBox="0 0 84 50" fill="none">
                        <circle cx="42" cy="27" r="20" stroke="rgba(255,255,255,0.22)" stroke-width="1" stroke-dasharray="2 4" />
                        <circle cx="42" cy="27" r="10" stroke="rgba(255,255,255,0.12)" stroke-width="1" />
                        <circle cx="42" cy="27" r="2.8" fill="#FFFFFF" />
                        <g fill="currentColor">
                            <rect class="install-led" x="38" y="3" width="8" height="6" rx="2" />
                            <rect class="install-led" x="24" y="8" width="7" height="6" rx="2" style="animation-delay: -0.3s" />
                            <rect class="install-led" x="53" y="8" width="7" height="6" rx="2" style="animation-delay: -0.6s" />
                            <rect class="install-led" x="17" y="33" width="7" height="6" rx="2" style="animation-delay: -0.9s" />
                            <rect class="install-led" x="60" y="33" width="7" height="6" rx="2" style="animation-delay: -1.2s" />
                        </g>
                    </svg>
                {:else if feature.id === "cast"}
                    <svg width="84" height="50" viewBox="0 0 84 50" fill="none" stroke-linecap="round" stroke-linejoin="round">
                        <g stroke="currentColor" stroke-width="1.5">
                            <rect x="5" y="17" width="16" height="16" rx="4" />
                            <path d="M10 25h6" />
                            <path class="install-led" d="M27 19a8 8 0 0 1 0 12" />
                            <path class="install-led" d="M32 15a13 13 0 0 1 0 20" style="animation-delay: -0.45s" />
                            <path class="install-led" d="M37 11a18 18 0 0 1 0 28" style="animation-delay: -0.9s" />
                        </g>
                        <g stroke="rgba(255,255,255,0.65)" stroke-width="1.4">
                            <rect x="51" y="10" width="13" height="30" rx="3" />
                            <circle cx="57.5" cy="31" r="3.2" />
                            <path d="M57.5 16h.01" />
                            <rect x="69" y="14" width="11" height="22" rx="3" />
                            <path d="M73 32h3" />
                        </g>
                    </svg>
                {:else}
                    <span class="flex flex-col items-center gap-0.5 leading-tight">
                        <span class="text-[8px] text-white/40">{$t("server.install_lyric_before")}</span>
                        <span class="text-[10px] font-bold whitespace-nowrap">
                            <span class="text-green-400">{$t("server.install_lyric_sung")}</span>
                            <span class="text-white/55">{$t("server.install_lyric_rest")}</span>
                        </span>
                        <span class="text-[8px] text-white/40">{$t("server.install_lyric_after")}</span>
                    </span>
                {/if}
            </span>

            <span class="flex flex-col gap-0.5 min-w-0">
                <span class="text-sm font-semibold text-neutral-800 dark:text-neutral-50">{feature.title}</span>
                <span class="text-xs leading-snug text-neutral-500 dark:text-[#A3ACA7]">{feature.description}</span>
            </span>
        </div>
    {/each}
</div>
