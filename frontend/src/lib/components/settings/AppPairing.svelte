<script lang="ts">
    // Appairage d'une application RustMusic (Desktop, mobile) : un code court à saisir et
    // un QR code à scanner, valables quelques minutes. L'interface suit l'appairage et se
    // referme quand l'appareil est connecté.
    import Icon from "@iconify/svelte";
    import { onDestroy } from "svelte";
    import { t } from "$lib/i18n/i18n";
    import OptionGroup from "$lib/components/ui/input/OptionGroup.svelte";
    import OptionItem from "$lib/components/ui/input/OptionItem.svelte";
    import OptionBlock from "$lib/components/ui/input/OptionBlock.svelte";
    import GhostButton from "$lib/components/ui/button/GhostButton.svelte";
    import SettingsButton from "$lib/components/settings/SettingsButton.svelte";
    import SettingsNotice from "$lib/components/settings/SettingsNotice.svelte";
    import { sendJson } from "$lib/api/json";

    type Pairing = { id: string; code: string; expires_in: number; uri: string; qr_svg: string };
    type Etat = "pending" | "paired" | "expired";

    let pairing = $state<Pairing | null>(null);
    let etat = $state<Etat>("pending");
    let restant = $state(0);
    let notice = $state<string | null>(null);
    let busy = $state(false);
    let minuteur: ReturnType<typeof setInterval> | undefined;

    // L'adresse mise dans le QR code est celle de ce navigateur : « localhost » ne mène
    // nulle part depuis un téléphone.
    const adresse = typeof window !== "undefined" ? window.location.origin : "";
    const locale = typeof window !== "undefined" && ["localhost", "127.0.0.1", "[::1]"].includes(window.location.hostname);

    function arreter() {
        if (minuteur) clearInterval(minuteur);
        minuteur = undefined;
    }
    onDestroy(arreter);

    async function ouvrir() {
        arreter();
        busy = true;
        notice = null;
        const { result, error } = await sendJson<Pairing>("/api/auth/pairing", "POST", { server_url: adresse });
        busy = false;
        if (!result?.valid || !result.data) {
            notice = error ?? Object.values(result?.errors ?? {})[0] ?? null;
            return;
        }
        pairing = result.data;
        etat = "pending";
        restant = pairing.expires_in;
        let tic = 0;
        minuteur = setInterval(async () => {
            restant = Math.max(0, restant - 1);
            if (restant === 0) {
                etat = "expired";
                arreter();
                return;
            }
            // L'appareil s'est-il connecté ? (toutes les deux secondes)
            if (++tic % 2 === 0 && pairing) {
                const { result } = await sendJson<{ status: Etat }>(`/api/auth/pairing/${pairing.id}`);
                const statut = result?.data?.status;
                if (statut === "paired" || statut === "expired") {
                    etat = statut;
                    arreter();
                }
            }
        }, 1000);
    }

    function fermer() {
        arreter();
        pairing = null;
    }

    const mmss = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
</script>

<OptionGroup foldKey="server.pairing" title={$t("server.pairing_title")} hint={$t("server.pairing_hint")}>
    {#if pairing && etat === "pending"}
        <OptionBlock keywords="appairage qr code desktop mobile" class="flex max-sm:flex-col items-center gap-6 px-5 py-5">
            <!-- Le QR code, toujours sur fond blanc pour les lecteurs -->
            <div class="shrink-0 w-44 h-44 p-2 rounded-2xl bg-white shadow-sm [&_svg]:w-full [&_svg]:h-full" aria-label={$t("server.pairing_scan")}>
                {@html pairing.qr_svg}
            </div>
            <div class="min-w-0 flex flex-col gap-3">
                <p class="text-[14px] leading-snug text-(--rg-tx2) text-pretty">{$t("server.pairing_scan")}</p>
                <span class="self-start font-mono text-[26px] font-bold tracking-[0.12em] px-3.5 py-1.5 rounded-xl bg-(--rg-gbg) text-(--rg-gtx) select-all">
                    {pairing.code}
                </span>
                <span class="flex items-center gap-1.5 text-[13px] text-(--rg-mu) tabular-nums">
                    <Icon icon="material-symbols:timer-outline-rounded" width="16" />
                    {$t("server.pairing_expires").replace("{t}", mmss(restant))}
                </span>
                {#if locale}
                    <p class="flex items-start gap-1.5 text-[12.5px] leading-snug text-amber-600 dark:text-amber-400">
                        <Icon icon="material-symbols:warning-outline-rounded" width="16" class="shrink-0 mt-px" />
                        {$t("server.pairing_localhost")}
                    </p>
                {/if}
                <div><GhostButton icon="material-symbols:close-rounded" label={$t("server.pairing_close")} onclick={fermer} /></div>
            </div>
        </OptionBlock>
    {:else}
        {#if pairing && etat === "paired"}
            <OptionBlock keywords="" class="flex items-center gap-3 px-5 py-4">
                <Icon icon="material-symbols:check-circle-rounded" width="22" class="shrink-0 text-(--rg-g)" />
                <span class="flex flex-col">
                    <b class="text-[14px] text-(--rg-tx)">{$t("server.pairing_done")}</b>
                    <span class="text-[13px] text-(--rg-mu)">{$t("server.pairing_done_desc")}</span>
                </span>
            </OptionBlock>
        {:else if pairing && etat === "expired"}
            <OptionBlock keywords="" class="flex items-center gap-3 px-5 py-4">
                <Icon icon="material-symbols:timer-off-outline-rounded" width="22" class="shrink-0 text-(--rg-mu)" />
                <span class="text-[13px] text-(--rg-mu)">{$t("server.pairing_expired")}</span>
            </OptionBlock>
        {/if}
        <OptionItem title={$t("server.pairing_action")} desc={$t("server.pairing_desc")} keywords="appairage qr code desktop mobile application">
            <SettingsButton icon="material-symbols:qr-code-2-rounded" label={pairing ? $t("server.pairing_new") : $t("server.pairing_action")} busy={busy} onclick={ouvrir} />
        </OptionItem>
    {/if}
    {#if notice}
        <OptionBlock keywords="" class="px-5 py-3"><SettingsNotice error={notice} /></OptionBlock>
    {/if}
</OptionGroup>
