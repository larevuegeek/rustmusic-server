<script lang="ts">
  // Association AirPlay 2 : l'appareil affiche un code, saisi ici une seule fois. Un code faux
  // ou expiré en fait afficher un autre ; fermer la fenêtre abandonne l'association.
  import Icon from "@iconify/svelte";
  import { onDestroy, onMount, tick } from "svelte";

  import { sendJson } from "#lib/api/json.ts";
  import { failureOf } from "#lib/api/notify.ts";
  import type { PairingOutcome } from "#lib/actions/airplay/AirplayPairingAction.ts";
  import FormInput from "#lib/components/ui/input/FormInput.svelte";
  import PopinFooter from "#lib/components/ui/popin/PopinFooter.svelte";
  import { t } from "#lib/i18n/i18n.ts";
  import { popinStore } from "#lib/stores/ui/popin/popin.store.ts";

  let { device, onoutcome }: { device: { id: string; name: string }; onoutcome: (outcome: PairingOutcome) => void } = $props();

  type Started = { attempt: number; airplay1: boolean };

  let phase = $state<"starting" | "code" | "checking" | "failed">("starting");
  let code = $state("");
  let error = $state<string | null>(null);
  let airplay1 = $state(false);
  let attempt: number | null = null;
  let closed = false;
  let outcome: PairingOutcome = null;

  const cancel = (n: number) => void sendJson(`/api/network/pairing/${n}`, "DELETE");

  async function start() {
    phase = "starting";
    code = "";
    attempt = null;
    const answer = await sendJson<Started>("/api/network/pairing", "POST", { id: device.id });
    const started = answer.result?.data;
    if (closed) {
      if (started) cancel(started.attempt);
      return;
    }
    if (!started) {
      error = failureOf(answer);
      phase = "failed";
      return;
    }
    attempt = started.attempt;
    airplay1 = started.airplay1;
    phase = "code";
    await tick();
    document.getElementById("airplay-code")?.focus();
  }

  async function submit() {
    if (phase !== "code" || !code.trim()) return;
    phase = "checking";
    error = null;
    const answer = await sendJson("/api/network/pairing/code", "POST", { attempt, code: code.trim() });
    if (closed) return;
    if (answer.result?.valid) {
      attempt = null;
      finish("paired");
      return;
    }
    error = failureOf(answer);
    const reason = answer.result?.codes?.code;
    if (reason === "airplay_wrong_code" || reason === "airplay_pairing_expired") await start();
    else phase = "failed";
  }

  function finish(result: PairingOutcome) {
    outcome = result;
    popinStore.close();
  }

  onMount(start);
  onDestroy(() => {
    closed = true;
    if (attempt !== null) cancel(attempt);
    onoutcome(outcome);
  });
</script>

<div class="flex-1 min-h-0 overflow-y-auto flex flex-col gap-4 px-6 pt-4 pb-5">
  {#if error}
    <p role="alert" class="flex items-start gap-2 text-sm text-red-600 dark:text-red-400">
      <Icon icon="material-symbols:error-outline-rounded" width="18" class="shrink-0 mt-px" />
      <span>{error}{#if phase === "code"}&nbsp;{$t("server.airplay2_code_new", { name: device.name })}{/if}</span>
    </p>
  {/if}
  {#if phase === "starting"}
    <p role="status" class="flex items-center gap-2.5 min-h-11 text-sm text-(--rg-tx2)">
      <Icon icon="lucide:loader-2" width="18" class="shrink-0 animate-spin" />{$t("server.airplay2_code_starting", { name: device.name })}
    </p>
  {:else if phase !== "failed"}
    <label for="airplay-code" class="text-sm leading-normal text-(--rg-tx2)">{$t("server.airplay2_code_ask", { name: device.name })}</label>
    <FormInput id="airplay-code" bind:value={code} inputmode="numeric" placeholder={$t("server.airplay2_code_label")} disabled={phase === "checking"} onenter={submit} />
  {/if}
  {#if airplay1}
    <button type="button" class="self-start text-[13px] font-semibold text-(--rg-mu) underline underline-offset-2 cursor-pointer hover:text-(--rg-tx)"
            onclick={() => finish("airplay1")}>{$t("server.airplay2_use_v1")}</button>
  {/if}
</div>

<PopinFooter
  cancelLabel={$t("common.cancel")}
  oncancel={() => popinStore.close()}
  submitLabel={phase === "failed" ? $t("common.retry") : $t("server.airplay2_code_submit")}
  submitIcon={phase === "failed" ? "lucide:rotate-cw" : "lucide:check"}
  onsubmit={() => { if (phase === "failed") { error = null; void start(); } else void submit(); }}
  submitDisabled={phase === "starting" || (phase === "code" && !code.trim())}
  busy={phase === "checking"}
/>
