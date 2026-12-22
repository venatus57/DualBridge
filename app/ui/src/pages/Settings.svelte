<script lang="ts">
  import { onMount } from "svelte";
  import { api } from "../lib/api";
  import Icon from "../lib/components/Icon.svelte";
  import PageHeader from "../lib/components/PageHeader.svelte";
  import Slider from "../lib/components/Slider.svelte";
  import Toggle from "../lib/components/Toggle.svelte";
  import { LANGUAGES, t } from "../lib/i18n.svelte";
  import { app, change, checkForUpdate, refreshOverview } from "../lib/store.svelte";

  const s = $derived(app.settings);
  const o = $derived(app.overview);
  let autostart = $state(false);

  onMount(async () => {
    autostart = await api.getAutostart().catch(() => false);
    await refreshOverview();
  });

  async function setAutostart(on: boolean) {
    try {
      await api.setAutostart(on);
    } catch {
      autostart = !on;
    }
  }

  // While a driver is missing, look again every few seconds: its line turns
  // green by itself once the installer is done.
  $effect(() => {
    if (o?.platform !== "windows") return;
    if (o.virtual_status === "ready" && o.hidhide_installed) return;
    const id = setInterval(() => refreshOverview().catch(() => {}), 3000);
    return () => clearInterval(id);
  });

  // Saved once the slider rests, not at every step of the drag; a saved value
  // coming back meanwhile doesn't pull the knob back.
  let mouseSpeed = $state(1);
  let speedTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    const saved = s.touch_mouse_speed;
    if (speedTimer === undefined) mouseSpeed = saved;
  });
  function setMouseSpeed(v: number) {
    clearTimeout(speedTimer);
    speedTimer = setTimeout(() => {
      speedTimer = undefined;
      change(api.setPreferences({ touch_mouse_speed: v }));
    }, 250);
  }

  const REPO = "https://github.com/venatus57/DualBridge";
</script>

<section class="page">
  <PageHeader num={5} title={t("settings.title")} />

  <div class="cols">
    <div class="col">
      <div class="card stack">
        <h2>{t("settings.general")}</h2>
        <div class="row">
          <span class="label">{t("settings.language")}</span>
          <div class="spacer"></div>
          <select value={s.language ?? ""} onchange={(e) => change(api.setPreferences({ language: e.currentTarget.value || null }))}>
            <option value="">{t("settings.language.auto")}</option>
            {#each LANGUAGES as l (l.code)}
              <option value={l.code}>{l.name}</option>
            {/each}
          </select>
        </div>
        <Toggle label={t("settings.autostart")} bind:checked={autostart} onchange={setAutostart} />
        <Toggle label={t("settings.tray")} checked={s.minimize_to_tray} onchange={(v) => change(api.setPreferences({ minimize_to_tray: v }))} />
        <Toggle label={t("settings.startMinimized")} checked={s.start_minimized} onchange={(v) => change(api.setPreferences({ start_minimized: v }))} />
        <Toggle label={t("settings.autoProfile")} checked={s.auto_profile_switch} onchange={(v) => change(api.setPreferences({ auto_profile_switch: v }))} />
      </div>

      <!-- The mouse is moved through Windows only. -->
      {#if o?.platform === "windows"}
        <div class="card stack">
          <h2>{t("settings.touchMouse")}</h2>
          <p class="hint">{t("settings.touchMouse.hint")}</p>
          <Slider
            label={t("settings.touchMouse.speed")}
            bind:value={mouseSpeed}
            min={0.2}
            max={4}
            step={0.1}
            format={(v) => `×${v.toFixed(1)}`}
            left={t("settings.touchMouse.slow")}
            right={t("settings.touchMouse.fast")}
            onchange={setMouseSpeed}
          />
        </div>
      {/if}

      <div class="card stack">
        <h2>{t("settings.alerts")}</h2>
        <p class="hint">{t("settings.alerts.hint")}</p>
        <Toggle
          label={t("settings.alerts.lowBattery")}
          hint={t("settings.alerts.lowBattery.hint")}
          checked={s.notifications.low_battery}
          onchange={(v) => change(api.setPreferences({ notifications: { ...s.notifications, low_battery: v } }))}
        />
        <Toggle
          label={t("settings.alerts.disconnect")}
          hint={t("settings.alerts.disconnect.hint")}
          checked={s.notifications.disconnect}
          onchange={(v) => change(api.setPreferences({ notifications: { ...s.notifications, disconnect: v } }))}
        />
        <Toggle
          label={t("settings.alerts.charged")}
          hint={t("settings.alerts.charged.hint")}
          checked={s.notifications.charged}
          onchange={(v) => change(api.setPreferences({ notifications: { ...s.notifications, charged: v } }))}
        />
        <Toggle
          label={t("settings.alerts.vibrate")}
          hint={t("settings.alerts.vibrate.hint")}
          checked={s.notifications.vibrate}
          onchange={(v) => change(api.setPreferences({ notifications: { ...s.notifications, vibrate: v } }))}
        />
      </div>

      <div class="card stack">
        <h2>{t("settings.battery")}</h2>
        <Toggle
          label={t("settings.batterySaver")}
          hint={t("settings.batterySaver.hint")}
          checked={s.battery_saver}
          onchange={(v) => change(api.setPreferences({ battery_saver: v }))}
        />
        <div class="row">
          <div class="stack-tight">
            <span>{t("settings.idleOff")}</span>
            <span class="hint">{t("settings.idleOff.hint")}</span>
          </div>
          <select value={String(s.idle_off_minutes)} onchange={(e) => change(api.setPreferences({ idle_off_minutes: Number(e.currentTarget.value) }))}>
            {#each [0, 5, 10, 15, 30, 60] as m (m)}
              <option value={String(m)}>{m === 0 ? t("settings.idleOff.never") : t("settings.idleOff.minutes", { n: m })}</option>
            {/each}
          </select>
        </div>
      </div>
    </div>
    <div class="col">
      <div class="card stack">
        <h2>{t("settings.drivers")}</h2>
        {#if o?.platform === "windows"}
          <div class="driver" class:ok={o.virtual_status === "ready"} class:bad={o.virtual_status !== "ready"}>
            <div class="stack-tight">
              <span class="label">{t("settings.vigem")}</span>
              <span class="hint">{t("settings.vigem.hint")}</span>
            </div>
            {#if o.virtual_status === "ready"}
              <span class="badge ok"><Icon name="check" size={13} />{t("settings.installed")}</span>
            {:else}
              <span class="badge bad">{t("settings.missing")}</span>
              <button class="primary" onclick={() => api.installDriver("vigembus")}>{t("settings.install")}</button>
            {/if}
          </div>
          <div class="driver" class:ok={o.hidhide_installed}>
            <div class="stack-tight">
              <span class="label">{t("settings.hidhide")}</span>
              <span class="hint">{t("settings.hidhide.hint")}</span>
            </div>
            {#if o.hidhide_installed}
              <span class="badge ok"><Icon name="check" size={13} />{t("settings.installed")}</span>
            {:else}
              <span class="badge">{t("settings.missing")}</span>
              <button onclick={() => api.installDriver("hidhide")}>{t("settings.install")}</button>
            {/if}
          </div>
          <Toggle
            label={t("settings.exclusive")}
            hint={o.hidhide_installed ? t("settings.exclusive.hint") : t("settings.exclusive.needsHidHide")}
            checked={s.exclusive_mode && o.hidhide_installed}
            disabled={!o.hidhide_installed}
            onchange={(v) => change(api.setPreferences({ exclusive_mode: v }))}
          />
          {#if o.hidhide_installed && s.exclusive_mode}
            <div class="row">
              <button onclick={async () => { await api.hideControllersNow(); setTimeout(refreshOverview, 3000); }}>{t("settings.hideNow")}</button>
              <span class="hint">{t("settings.hideNow.hint")}</span>
            </div>
          {/if}
          {#if o.hidhide_error}
            <p class="error small"><Icon name="alert" size={14} /> {t("settings.hidhide.error", { msg: o.hidhide_error })}</p>
          {/if}
          <p class="hint">{t("settings.steamTip")}</p>
        {:else if o?.platform === "macos"}
          <p class="muted">{t("settings.macos")}</p>
        {:else}
          <p class="muted">{t("settings.linux")}</p>
        {/if}
      </div>

      <div class="card stack">
        <h2>{t("settings.about")}</h2>
        <div class="about">
          <span class="about-name">Dual<b>Bridge</b></span>
          <span class="badge">{t("settings.version", { v: o?.version ?? "" })}</span>
        </div>
        <p class="muted small">{t("settings.license")}</p>
        <p class="muted small">{t("settings.photos")}</p>
        <Toggle label={t("settings.checkUpdates")} checked={s.check_updates} onchange={(v) => change(api.setPreferences({ check_updates: v }))} />
        <div class="row wrap">
          <button onclick={() => api.openUrl(REPO)}><Icon name="link" size={14} /> {t("settings.github")}</button>
          <button onclick={() => checkForUpdate(true)}>{t("settings.checkNow")}</button>
          <button onclick={() => (app.wizard = true)}>{t("settings.runWizard")}</button>
        </div>
      </div>
    </div>
  </div>
</section>

<style>
  .cols {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(420px, 1fr));
    gap: 18px;
    align-items: start;
  }
  .col {
    display: flex;
    flex-direction: column;
    gap: 18px;
    min-width: 0;
  }
  .driver {
    position: relative;
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 12px;
    padding: 12px 16px 12px 20px;
    background: var(--ink-2);
  }
  .driver::before {
    content: "";
    position: absolute;
    left: 0;
    top: 0;
    bottom: 0;
    width: 4px;
    background: var(--ink-4);
  }
  .driver.ok::before {
    background: var(--ok);
    box-shadow: 0 0 12px var(--ok);
  }
  .driver.bad::before {
    background: var(--hot);
    box-shadow: 0 0 12px var(--hot);
  }
  .stack-tight {
    flex: 1;
    min-width: 200px;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .error {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--hot);
  }
  .wrap {
    flex-wrap: wrap;
  }
  .about {
    display: flex;
    align-items: center;
    gap: 14px;
  }
  .about-name {
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 62%;
    font-size: 34px;
    line-height: 1;
    text-transform: uppercase;
  }
  .about-name b {
    font-weight: 900;
    color: var(--volt);
  }
</style>
