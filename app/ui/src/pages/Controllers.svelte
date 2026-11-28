<script lang="ts">
  import ControllerCard from "../lib/components/ControllerCard.svelte";
  import ControllerMirror from "../lib/components/ControllerMirror.svelte";
  import Icon from "../lib/components/Icon.svelte";
  import PageHeader from "../lib/components/PageHeader.svelte";
  import { api } from "../lib/api";
  import { t } from "../lib/i18n.svelte";
  import { app, change, toast } from "../lib/store.svelte";

  const wireless = $derived(app.controllers.some((c) => c.transport !== "usb"));

  async function powerOffAll() {
    const n = await api.powerOffAll();
    toast(t("controllers.powerOffAll.done", { n }));
  }
</script>

<section class="page">
  <PageHeader num={1} title={t("controllers.title")} subtitle={t("controllers.subtitle")}>
    <button
      class="saver"
      class:on={app.settings.battery_saver}
      aria-pressed={app.settings.battery_saver}
      onclick={() => change(api.setPreferences({ battery_saver: !app.settings.battery_saver }))}
      title={t("controllers.saver.hint")}
    >
      <Icon name="leaf" size={15} />
      {t("controllers.saver")}
    </button>
    {#if wireless}
      <button class="off-all" onclick={powerOffAll} title={t("controllers.powerOffAll.hint")}>
        <Icon name="power" size={15} />
        {t("controllers.powerOffAll")}
      </button>
    {/if}
  </PageHeader>

  {#if app.controllers.length === 0}
    <div class="card empty">
      <div class="scan" aria-hidden="true">
        <span class="halo"></span>
        <span class="ping"></span>
        <span class="ping p2"></span>
        <span class="floor"></span>
        <div class="float">
          <ControllerMirror model="dual_sense" color="#d9ff3d" light="#d9ff3d" leds={0b00100} width={290} />
        </div>
      </div>
      <div class="steps">
        <span class="kicker tag"><i></i>{t("controllers.empty.kicker")}</span>
        <h2 class="display">{t("controllers.empty.title")}</h2>
        <p class="muted">{t("controllers.empty.usb")}</p>
        <ol>
          <li><span class="n">01</span><span>{t("controllers.empty.ds5")}</span></li>
          <li><span class="n">02</span><span>{t("controllers.empty.ds4")}</span></li>
          <li><span class="n">03</span><span>{t("controllers.empty.switch")}</span></li>
        </ol>
        <p class="hint">{t("controllers.empty.then")}</p>
      </div>
    </div>
  {:else}
    <div class="grid-2">
      {#each app.controllers as c (c.identity)}
        <ControllerCard {c} />
      {/each}
    </div>
  {/if}
</section>

<style>
  .saver.on {
    --b-bg: var(--ok);
    --b-bg-hover: color-mix(in srgb, var(--ok) 85%, #fff);
    color: #04140b;
    font-weight: 800;
  }
  .saver.on::before {
    box-shadow: 0 0 24px -6px var(--ok);
  }
  .off-all:hover {
    color: var(--hot);
  }

  .empty {
    display: flex;
    align-items: center;
    gap: 48px;
    padding: 40px 44px;
    overflow: hidden;
  }
  .scan {
    position: relative;
    flex: none;
    width: 320px;
    height: 260px;
    display: grid;
    place-items: center;
  }
  /* A soft volt halo with slow pings, and a floor shadow under the floating controller. */
  .halo {
    position: absolute;
    inset: 4% -6%;
    background: radial-gradient(closest-side, rgba(217, 255, 61, 0.14), transparent 75%);
    animation: breathe 4s ease-in-out infinite;
  }
  .ping {
    position: absolute;
    left: 50%;
    top: 46%;
    width: 240px;
    height: 240px;
    margin: -120px 0 0 -120px;
    border-radius: 50%;
    border: 1px solid rgba(217, 255, 61, 0.4);
    opacity: 0;
    animation: ping 4s cubic-bezier(0.2, 0.6, 0.3, 1) infinite;
  }
  .p2 {
    animation-delay: 2s;
  }
  .floor {
    position: absolute;
    left: 20%;
    right: 20%;
    bottom: 6%;
    height: 26px;
    background: radial-gradient(closest-side, rgba(0, 0, 0, 0.7), transparent);
    animation: floor 4s ease-in-out infinite;
  }
  .float {
    position: relative;
    animation: float 4s ease-in-out infinite;
  }
  .steps {
    display: flex;
    flex-direction: column;
    gap: 14px;
    max-width: 540px;
  }
  .kicker {
    display: inline-flex;
    align-items: center;
    gap: 9px;
    color: var(--volt);
  }
  .kicker i {
    width: 8px;
    height: 8px;
    transform: skewX(var(--skew));
    background: var(--volt);
    box-shadow: 0 0 10px var(--volt);
    animation: blink 1.4s steps(2, jump-none) infinite;
  }
  .steps h2 {
    font-size: 40px;
    font-weight: 900;
    font-stretch: 62%;
  }
  ol {
    list-style: none;
    margin: 4px 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  li {
    display: flex;
    gap: 14px;
    align-items: baseline;
    padding: 10px 14px;
    background: var(--ink-2);
  }
  .n {
    flex: none;
    color: var(--volt);
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 62%;
    font-size: 20px;
    line-height: 1;
  }
  @keyframes ping {
    0% {
      transform: scale(0.5);
      opacity: 0.7;
    }
    100% {
      transform: scale(1.35);
      opacity: 0;
    }
  }
  @keyframes breathe {
    50% {
      opacity: 0.55;
    }
  }
  @keyframes floor {
    50% {
      transform: scaleX(0.82);
      opacity: 0.6;
    }
  }
  @keyframes float {
    50% {
      transform: translateY(-8px);
    }
  }
  @keyframes blink {
    50% {
      opacity: 0.2;
    }
  }
  @media (max-width: 960px) {
    .empty {
      flex-direction: column;
      align-items: flex-start;
    }
    .scan {
      align-self: center;
    }
  }
</style>
