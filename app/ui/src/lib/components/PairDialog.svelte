<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "../api";
  import { t, type Key } from "../i18n.svelte";
  import { toast } from "../store.svelte";
  import type { BtDevice, Model, PairError } from "../types";
  import Icon from "./Icon.svelte";

  // Pairs Bluetooth controllers without the system's settings: put the
  // controller in pairing mode, search, pair. Paired ones can be forgotten
  // (the usual fix for a controller that no longer reconnects).
  let { onclose }: { onclose: () => void } = $props();

  let dialog: HTMLDialogElement | undefined = $state();
  let scanning = $state(false);
  let searched = $state(false);
  let found: BtDevice[] = $state([]);
  let known: BtDevice[] = $state([]);
  let unsupported = $state(false);
  /** Address being paired, or just paired. */
  let pairing = $state("");
  let paired: string[] = $state([]);
  let forgetArmed = $state("");
  let forgetTimer: ReturnType<typeof setTimeout> | undefined;

  const MODEL_NAMES: Record<Model, string> = {
    dual_sense: "DualSense",
    dual_sense_edge: "DualSense Edge",
    dual_shock4: "DualShock 4",
    switch_pro: "Pro Controller",
  };
  const label = (d: BtDevice) => (d.model ? MODEL_NAMES[d.model] : t("pair.unknown"));
  // Once paired, a controller moves to the list below.
  const nearby = $derived(found.filter((d) => !d.paired && !paired.includes(d.address)));

  function explain(e: unknown) {
    const err = e as PairError;
    if (err?.kind === "unsupported") {
      unsupported = true;
      return;
    }
    const key = `pair.error.${err?.kind}` as Key;
    toast(err?.kind === "failed" ? t("pair.error.failed", { code: err.code }) : err?.kind ? t(key) : String(e), true);
  }

  async function loadKnown() {
    try {
      known = await api.bluetoothPaired();
    } catch (e) {
      explain(e);
    }
  }

  async function scan() {
    scanning = true;
    try {
      found = await api.bluetoothScan();
      known = found.filter((d) => d.paired);
    } catch (e) {
      explain(e);
    } finally {
      scanning = false;
      searched = true;
    }
  }

  async function pair(d: BtDevice) {
    pairing = d.address;
    try {
      await api.bluetoothPair(d.address);
      paired = [...paired, d.address];
      toast(t("pair.paired"));
      await loadKnown();
    } catch (e) {
      explain(e);
    } finally {
      pairing = "";
    }
  }

  async function forget(d: BtDevice) {
    if (forgetArmed !== d.address) {
      forgetArmed = d.address;
      clearTimeout(forgetTimer);
      forgetTimer = setTimeout(() => (forgetArmed = ""), 3500);
      return;
    }
    forgetArmed = "";
    try {
      await api.bluetoothForget(d.address);
      toast(t("pair.forgotten"));
      paired = paired.filter((a) => a !== d.address);
      found = found.filter((f) => f.address !== d.address);
      await loadKnown();
    } catch (e) {
      explain(e);
    }
  }

  onMount(() => {
    dialog?.showModal();
    loadKnown();
    return () => clearTimeout(forgetTimer);
  });
</script>

<dialog bind:this={dialog} class="pair" aria-labelledby="pair-title" oncancel={onclose} onclose={onclose}>
  <header>
    <h2 id="pair-title"><Icon name="bluetooth" size={20} />{t("pair.title")}</h2>
    <button class="ghost icon" aria-label="OK" onclick={() => dialog?.close()}><Icon name="x" size={18} /></button>
  </header>

  {#if unsupported}
    <p class="muted">{t("pair.unsupported")}</p>
  {:else}
    <div class="steps">
      <p class="label"><span class="n">01</span>{t("pair.step1")}</p>
      <ul>
        <li>{t("controllers.empty.ds5")}</li>
        <li>{t("controllers.empty.ds4")}</li>
        <li>{t("controllers.empty.switch")}</li>
      </ul>
      <p class="label"><span class="n">02</span>{t("pair.step2")}</p>
    </div>

    <div class="scan-row">
      <button class="primary" disabled={scanning} onclick={scan}>
        <Icon name="bluetooth" size={15} />
        {searched ? t("pair.scanAgain") : t("pair.scan")}
      </button>
      {#if scanning}
        <span class="scanning"><i></i>{t("pair.scanning")}</span>
      {/if}
    </div>
    {#if scanning}
      <div class="progress" aria-hidden="true"><span></span></div>
    {/if}

    {#if searched && !scanning}
      <section>
        <h3 class="tag">{t("pair.found")}</h3>
        {#if nearby.length === 0}
          <p class="hint">{t("pair.none")}</p>
        {:else}
          <ul class="devices">
            {#each nearby as d (d.address)}
              <li>
                <div class="who">
                  <b>{label(d)}</b>
                  <span class="hint">{d.name} · {d.address}</span>
                </div>
                <button class="primary" disabled={!!pairing} onclick={() => pair(d)}>
                  {pairing === d.address ? t("pair.pairing") : t("pair.pair")}
                </button>
              </li>
            {/each}
          </ul>
        {/if}
      </section>
    {/if}

    <section>
      <h3 class="tag">{t("pair.known")}</h3>
      <p class="hint">{t("pair.known.hint")}</p>
      {#if known.length === 0}
        <p class="hint">{t("pair.known.none")}</p>
      {:else}
        <ul class="devices">
          {#each known as d (d.address)}
            <li>
              <div class="who">
                <b>{label(d)}</b>
                <span class="hint">{d.name} · {d.address}</span>
              </div>
              {#if paired.includes(d.address)}
                <span class="badge ok"><Icon name="check" size={12} />{t("pair.new")}</span>
              {:else if d.connected}
                <span class="badge ok">{t("pair.connected")}</span>
              {/if}
              <button class="ghost forget" class:armed={forgetArmed === d.address} onclick={() => forget(d)}>
                {forgetArmed === d.address ? t("pair.forget.sure") : t("pair.forget")}
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </section>
  {/if}

  <footer>
    <button class="ghost" onclick={() => api.openBluetoothSettings().catch((e) => toast(String(e), true))}>
      <Icon name="settings" size={15} />
      {t("pair.settings")}
    </button>
  </footer>
</dialog>

<style>
  .pair {
    width: min(620px, calc(100vw - 48px));
    max-height: calc(100vh - 48px);
    overflow-y: auto;
    padding: 22px 26px 18px;
    color: var(--text);
    background:
      linear-gradient(180deg, rgba(242, 239, 230, 0.03), transparent 160px),
      var(--ink-1);
    border: 1px solid var(--line-2);
    border-top: 3px solid var(--volt);
    box-shadow: var(--shadow);
  }
  .pair::backdrop {
    background: rgba(5, 5, 7, 0.72);
    backdrop-filter: blur(3px);
  }
  .pair[open] {
    display: flex;
    flex-direction: column;
    gap: 16px;
    animation: rise 0.28s var(--ease-out);
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  h2 {
    display: flex;
    align-items: center;
    gap: 10px;
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 64%;
    font-size: 28px;
    text-transform: uppercase;
    color: var(--volt);
  }
  .steps {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .label {
    display: flex;
    align-items: baseline;
    gap: 10px;
    font-weight: 650;
  }
  .n {
    color: var(--volt);
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 62%;
    font-size: 18px;
  }
  .steps ul {
    margin: 0 0 4px 30px;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 5px;
    color: var(--text-2);
    font-size: 13px;
  }
  .scan-row {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  .scanning {
    display: inline-flex;
    align-items: center;
    gap: 9px;
    color: var(--text-2);
    font-size: 13px;
  }
  .scanning i {
    width: 8px;
    height: 8px;
    transform: skewX(var(--skew));
    background: var(--volt);
    box-shadow: 0 0 10px var(--volt);
    animation: blink 0.9s steps(2, jump-none) infinite;
  }
  /* The search lasts about six seconds. */
  .progress {
    height: 3px;
    background: var(--ink-3);
    overflow: hidden;
  }
  .progress span {
    display: block;
    height: 100%;
    background: var(--volt);
    animation: fill 6.4s linear forwards;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  h3 {
    color: var(--text-2);
  }
  .devices {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .devices li {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 14px;
    background: var(--ink-2);
  }
  .who {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .who .hint {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .forget.armed {
    color: var(--hot);
  }
  footer {
    display: flex;
    justify-content: flex-end;
    padding-top: 6px;
    border-top: 1px solid var(--line);
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(14px);
    }
  }
  @keyframes fill {
    from {
      width: 0;
    }
    to {
      width: 100%;
    }
  }
  @keyframes blink {
    50% {
      opacity: 0.2;
    }
  }
</style>
