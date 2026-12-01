/**
 * Télécommande d'ampli (0.4) : l'ampli piloté, ses capacités et son état. Le moteur
 * de la 0.4 poussait l'état (`amp-remote-state`) ; ici le serveur ne pousse rien,
 * on relit donc `GET /api/network` à intervalle tant que la télécommande est affichée.
 * Les appareils du réseau sont ceux de la maison : réservés aux administrateurs.
 */

import { get, writable } from "svelte/store";

import { sendJson } from "$lib/api/json";
import { sendOrToast } from "$lib/api/notify";
import { outputStore } from "$lib/stores/audio/output.store";
import { toasts } from "$lib/stores/ui/popin/toast/toast.store";

export type AmpBrand = "onkyo" | "denon" | "yamaha";
export type AmpZone = "main" | "zone2";

export type Amp = { id: string; name: string; brand: AmpBrand; model: string; ip: string; port: number };
export type AmpChoice = { id: string; name: string };
export type AmpZoneState = { power: boolean; volume: number | null; muted: boolean; input: string | null };
export type AmpNetLine = { text: string; kind: string };
export type AmpNet = {
  title: string;
  count: number;
  cursor: number | null;
  lines: AmpNetLine[];
  playback: boolean;
  track: string;
  artist: string;
  album: string;
  time: string;
  status: "play" | "pause" | "stop" | "";
  cover_rev: number;
};
export type AmpNavKey = "up" | "down" | "left" | "right" | "enter" | "back" | "home" | "menu";
export type AmpTransport = "play_pause" | "stop" | "next" | "previous" | "repeat" | "shuffle";

export type AmpView = {
  amp: Amp;
  caps: {
    inputs: AmpChoice[];
    modes: AmpChoice[];
    volume_max: number;
    volume_step: number;
    tone: { min: number; max: number; step: number } | null;
    zone2: boolean;
  };
  state: {
    connected: boolean;
    main: AmpZoneState;
    zone2: AmpZoneState | null;
    mode: AmpChoice | null;
    bass: number | null;
    treble: number | null;
    net: AmpNet;
  };
};

export type AmpCommand =
  | { type: "power"; zone: AmpZone; on: boolean }
  | { type: "volume"; zone: AmpZone; value: number }
  | { type: "volume_step"; zone: AmpZone; up: boolean }
  | { type: "mute"; zone: AmpZone; on: boolean }
  | { type: "input"; zone: AmpZone; id: string }
  | { type: "mode"; id: string }
  | { type: "bass"; value: number }
  | { type: "treble"; value: number }
  | { type: "nav"; key: AmpNavKey }
  | { type: "net_select"; line: number }
  | { type: "transport"; action: AmpTransport };

/** Familles d'appareils du réseau activées sur le serveur (GET/PUT /api/network/settings). */
export type NetworkFamilies = { upnp: boolean; airplay: boolean; amp: boolean };

type State = {
  /** Télécommande activée sur le serveur (famille `amp`). */
  enabled: boolean;
  view: AmpView | null;
  /** Pochette de l'écran réseau (adresse `data:`). */
  cover: string | null;
  found: Amp[];
  searching: boolean;
  searched: boolean;
};

type NetworkStatus = { amp: AmpView | null };

/** Marques prises en charge, pour l'affichage. */
export const AMP_BRANDS: Record<AmpBrand, string> = { onkyo: "Onkyo · Pioneer · Integra", denon: "Denon · Marantz", yamaha: "Yamaha" };

// Relecture de l'état : vive quand le panneau est sorti, lente sinon (languette et voyant).
const POLL_OPEN = 1500;
const POLL_IDLE = 8000;

function createStore() {
  const writer = writable<State>({ enabled: false, view: null, cover: null, found: [], searching: false, searched: false });
  const { subscribe, update } = writer;
  let timer: ReturnType<typeof setTimeout> | null = null;
  let users = 0;
  let open = false;
  let coverRev = -1;

  async function applyView(view: AmpView | null) {
    update((s) => ({ ...s, view }));
    // La pochette ne change qu'avec son numéro de révision : pas de transfert inutile
    const rev = view?.state.net.cover_rev ?? -1;
    if (rev === coverRev) return;
    coverRev = rev;
    const cover = view ? (await sendJson<string | null>("/api/network/amp/cover")).result?.data ?? null : null;
    update((s) => ({ ...s, cover }));
  }

  async function refresh(): Promise<void> {
    const { result } = await sendJson<NetworkStatus>("/api/network");
    if (result?.valid) await applyView(result.data?.amp ?? null);
  }

  function schedule() {
    if (timer) clearTimeout(timer);
    if (users === 0) return;
    timer = setTimeout(async () => {
      if (get(writer).enabled && document.visibilityState === "visible") await refresh();
      schedule();
    }, open ? POLL_OPEN : POLL_IDLE);
  }

  /** Réglage serveur et état ; rend la fonction qui arrête la relecture. */
  function init(): () => void {
    users++;
    void (async () => {
      const { result } = await sendJson<NetworkFamilies>("/api/network/settings");
      const enabled = !!result?.data?.amp;
      update((s) => ({ ...s, enabled }));
      if (enabled) await refresh();
      schedule();
    })();
    return () => {
      users = Math.max(0, users - 1);
      if (users === 0 && timer) clearTimeout(timer);
    };
  }

  /** Panneau sorti : l'afficheur suit l'ampli de près. */
  function setOpen(value: boolean) {
    if (open === value) return;
    open = value;
    if (open && get(writer).enabled) void refresh();
    schedule();
  }

  async function discover(): Promise<void> {
    update((s) => ({ ...s, searching: true }));
    const { result } = await sendJson<Amp[]>("/api/network/amps");
    update((s) => ({ ...s, found: result?.data ?? s.found, searched: true, searching: false }));
  }

  async function select(amp: Amp | null): Promise<void> {
    const { result, error } = await sendJson<NetworkStatus>("/api/network/amp", "PUT", { amp });
    if (error || !result?.valid) {
      toasts.push({ type: "error", title: error ?? Object.values(result?.errors ?? {})[0] ?? "" });
      return;
    }
    await applyView(result.data?.amp ?? null);
  }

  /** Commande envoyée à l'ampli ; le serveur répond avec l'état qui suit. */
  async function send(command: AmpCommand): Promise<void> {
    const { result, error } = await sendJson<NetworkStatus>("/api/network/amp/command", "POST", command);
    if (error) {
      toasts.push({ type: "error", title: error });
      return;
    }
    if (result?.valid) await applyView(result.data?.amp ?? null);
  }

  /** Active ou coupe la télécommande sur le serveur, sans toucher aux lecteurs réseau. */
  async function setEnabled(on: boolean): Promise<void> {
    // Par la sortie réseau : le menu des sorties du lecteur suit le même réglage
    if (get(outputStore).families) {
      await outputStore.setFamily("amp", on);
    } else {
      const { result } = await sendJson<NetworkFamilies>("/api/network/settings");
      await sendOrToast("/api/network/settings", "PUT", { upnp: false, airplay: false, ...result?.data, amp: on });
    }
    update((s) => ({ ...s, enabled: on, searched: false, found: on ? s.found : [] }));
    if (on) await refresh();
    else await applyView(null);
  }

  return { subscribe, init, setOpen, refresh, discover, select, send, setEnabled };
}

export const ampRemoteStore = createStore();
