<script lang="ts">
  import { api } from "../lib/api";
  import Icon from "../lib/components/Icon.svelte";
  import PageHeader from "../lib/components/PageHeader.svelte";
  import Segmented from "../lib/components/Segmented.svelte";
  import Slider from "../lib/components/Slider.svelte";
  import StickTest from "../lib/components/StickTest.svelte";
  import Toggle from "../lib/components/Toggle.svelte";
  import TriggerEffectEditor from "../lib/components/TriggerEffectEditor.svelte";
  import { DEFAULT_TARGETS, defaultMapping, defaultProfile } from "../lib/defaults";
  import { t, type Key } from "../lib/i18n.svelte";
  import { app, change, editedProfile, flushProfile, saveProfileSoon, toast } from "../lib/store.svelte";
  import type { ButtonTarget, Profile, StickConfig } from "../lib/types";

  type Tab = "general" | "buttons" | "sticks" | "triggers" | "vibration";
  let tab: Tab = $state("general");

  const profile = $derived(editedProfile());
  const isDefault = $derived(app.settings.profiles[0]?.name === profile.name);

  let nameDraft = $state("");
  let gameDraft = $state("");
  // Deleting takes two clicks: the first one arms the button for a moment.
  let deleteArmed = $state(false);
  let deleteTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    nameDraft = profile.name;
    deleteArmed = false;
  });

  function save() {
    saveProfileSoon(profile);
  }

  async function select(name: string) {
    await flushProfile();
    app.editing = name;
  }

  function uniqueName(base: string): string {
    const names = new Set(app.settings.profiles.map((p) => p.name));
    if (!names.has(base)) return base;
    for (let i = 2; ; i++) if (!names.has(`${base} ${i}`)) return `${base} ${i}`;
  }

  async function create(from?: Profile) {
    await flushProfile();
    const name = uniqueName(from ? from.name : t("profiles.new"));
    const p: Profile = from ? { ...($state.snapshot(from) as Profile), name, games: [] } : defaultProfile(name);
    if (await change(api.saveProfile(p, null))) app.editing = name;
  }

  async function remove() {
    if (isDefault) return;
    clearTimeout(deleteTimer);
    if (!deleteArmed) {
      deleteArmed = true;
      deleteTimer = setTimeout(() => (deleteArmed = false), 3500);
      return;
    }
    deleteArmed = false;
    await flushProfile();
    await change(api.deleteProfile(profile.name));
  }

  function rename() {
    const name = nameDraft.trim();
    if (!name || name === profile.name) {
      nameDraft = profile.name;
      return;
    }
    if (app.settings.profiles.some((p) => p.name === name)) {
      toast(t("profiles.nameTaken", { name }), true);
      nameDraft = profile.name;
      return;
    }
    const old = profile.name;
    profile.name = name;
    app.editing = name;
    saveProfileSoon(profile, old, 0);
  }

  function addGame() {
    const g = gameDraft.trim();
    if (!g) return;
    const exe = /\.[a-z0-9]+$/i.test(g) ? g : `${g}.exe`;
    if (!profile.games.some((x) => x.toLowerCase() === exe.toLowerCase())) profile.games.push(exe);
    gameDraft = "";
    save();
  }

  // Buttons ----------------------------------------------------------------
  const BUTTONS = [
    "cross", "circle", "square", "triangle", "l1", "r1", "l3", "r3",
    "share", "options", "ps", "touchpad", "dpad_up", "dpad_down", "dpad_left", "dpad_right",
    "mute", "left_paddle", "right_paddle",
  ];
  const TARGETS: ButtonTarget[] = [
    "a", "b", "x", "y", "left_shoulder", "right_shoulder", "left_trigger", "right_trigger",
    "back", "start", "guide", "left_thumb", "right_thumb",
    "dpad_up", "dpad_down", "dpad_left", "dpad_right", "none",
  ];

  function targetOf(button: string): ButtonTarget {
    const o = [...profile.mapping.buttons].reverse().find(([b]) => b === button);
    return o ? o[1] : ((DEFAULT_TARGETS[button] ?? "none") as ButtonTarget);
  }

  function setTarget(button: string, target: ButtonTarget) {
    profile.mapping.buttons = profile.mapping.buttons.filter(([b]) => b !== button);
    if ((DEFAULT_TARGETS[button] ?? "none") !== target) profile.mapping.buttons.push([button, target]);
    save();
  }

  function resetButtons() {
    profile.mapping.buttons = [];
    save();
  }

  const pct = (v: number) => `${Math.round(v * 100)} %`;
  const tabs = $derived(
    (["general", "buttons", "sticks", "triggers", "vibration"] as Tab[]).map((v) => ({
      value: v,
      label: t(`profiles.section.${v}` as Key),
    })),
  );
  const firstController = $derived(app.controllers[0]);
</script>

{#snippet stickEditor(title: string, s: StickConfig, which: "left" | "right")}
  <div class="card stack">
    <div class="row">
      <h2>{title}</h2>
      <div class="spacer"></div>
      <button class="ghost icon" aria-label="reset" onclick={() => { Object.assign(s, defaultMapping().left_stick); save(); }}>↺</button>
    </div>
    <div class="stick-grid">
      <StickTest config={s} x={which === "left" ? firstController?.input.lx : firstController?.input.rx} y={which === "left" ? firstController?.input.ly : firstController?.input.ry} />
      <div class="stack">
        <Toggle label={t("profiles.digital")} hint={t("profiles.digital.hint")} bind:checked={s.digital} onchange={save} />
        {#if s.digital}
          <Toggle label={t("profiles.rapid")} hint={t("profiles.rapid.hint")} bind:checked={s.rapid} onchange={save} />
          {#if s.rapid}
            <Slider label={t("profiles.rapidSensitivity")} hint={t("profiles.rapidSensitivity.hint")} bind:value={s.rapid_sensitivity} min={0.03} max={0.3} step={0.01} format={pct} onchange={save} />
          {:else}
            <Slider label={t("profiles.digitalThreshold")} hint={t("profiles.digitalThreshold.hint")} bind:value={s.digital_threshold} min={0.1} max={0.9} step={0.05} format={pct} onchange={save} />
          {/if}
          <Slider label={t("profiles.diagonalWidth")} hint={t("profiles.diagonalWidth.hint")} bind:value={s.diagonal_width} min={0} max={60} step={5} format={(v) => `${v}°`} onchange={save} />
        {:else}
          <Slider label={t("profiles.deadzone")} hint={t("profiles.deadzone.hint")} bind:value={s.deadzone} min={0} max={0.5} step={0.01} format={pct} onchange={save} />
          <Slider label={t("profiles.antiDeadzone")} hint={t("profiles.antiDeadzone.hint")} bind:value={s.anti_deadzone} min={0} max={0.5} step={0.01} format={pct} onchange={save} />
          <Slider label={t("profiles.outer")} bind:value={s.outer} min={0.5} max={1} step={0.01} format={pct} onchange={save} />
          <Slider label={t("profiles.curve")} hint={t("profiles.curve.hint")} bind:value={s.curve} min={0.3} max={3} step={0.05} format={(v) => v.toFixed(2)} onchange={save} />
        {/if}
        <div class="inverts">
          <Toggle label={t("profiles.invertX")} bind:checked={s.invert_x} onchange={save} />
          <Toggle label={t("profiles.invertY")} bind:checked={s.invert_y} onchange={save} />
        </div>
      </div>
    </div>
  </div>
{/snippet}

<section class="page">
  <PageHeader num={4} title={t("profiles.title")} subtitle={t("profiles.subtitle")} />

  <div class="layout">
    <aside class="list">
      {#each app.settings.profiles as p, i (p.name)}
        <button class="item" class:active={p.name === profile.name} onclick={() => select(p.name)}>
          <span class="idx">{String(i + 1).padStart(2, "0")}</span>
          <span class="name">{p.name}</span>
          <span class="meta">
            {#if i === 0}{t("profiles.default")}{:else if p.games.length}<Icon name="game" size={12} />{p.games.length}{/if}
          </span>
        </button>
      {/each}
      <div class="divider"></div>
      <button class="ghost" onclick={() => create()}><Icon name="plus" size={14} /> {t("profiles.new")}</button>
      <button class="ghost" onclick={() => create(profile)}><Icon name="copy" size={14} /> {t("profiles.duplicate")}</button>
      <button class="ghost danger" class:armed={deleteArmed} disabled={isDefault} onclick={remove}>
        <Icon name="trash" size={14} />
        {deleteArmed ? t("profiles.deleteSure") : t("profiles.delete")}
      </button>
    </aside>

    <div class="stack editor">
      <Segmented big options={tabs} value={tab} onchange={(v) => (tab = v)} />

      {#if tab === "general"}
        <div class="card stack">
          <div class="field">
            <label for="profile-name">{t("profiles.name")}</label>
            <input id="profile-name" type="text" bind:value={nameDraft} onblur={rename} onkeydown={(e) => e.key === "Enter" && rename()} />
            {#if isDefault}<span class="hint">{t("profiles.defaultHint")}</span>{/if}
          </div>
          <div class="field">
            <span class="label">{t("profiles.virtual")}</span>
            <Segmented
              options={[
                { value: "xbox360", label: t("profiles.virtual.xbox360") },
                { value: "none", label: t("profiles.virtual.none") },
              ]}
              value={profile.virtual_kind}
              onchange={(v) => { profile.virtual_kind = v; save(); }}
            />
            <span class="hint">{t("profiles.virtual.hint")}</span>
          </div>
        </div>
        <div class="card stack">
          <div class="field">
            <span class="label">{t("profiles.games")}</span>
            <span class="hint">{t("profiles.games.hint")}</span>
          </div>
          <div class="row">
            <input type="text" placeholder={t("profiles.games.placeholder")} bind:value={gameDraft} onkeydown={(e) => e.key === "Enter" && addGame()} />
            <button onclick={addGame}>{t("profiles.games.add")}</button>
          </div>
          {#if profile.games.length === 0}
            <p class="muted small">{t("profiles.games.none")}</p>
          {:else}
            <div class="chips">
              {#each profile.games as g, i (g)}
                <span class="chip"><Icon name="game" size={13} />{g}<button class="ghost icon" aria-label="remove" onclick={() => { profile.games.splice(i, 1); save(); }}><Icon name="x" size={12} /></button></span>
              {/each}
            </div>
          {/if}
        </div>
      {:else if tab === "buttons"}
        <div class="card stack">
          <div class="row">
            <p class="hint">{t("profiles.buttons.hint")}</p>
            <div class="spacer"></div>
            <button onclick={resetButtons}>{t("profiles.buttons.reset")}</button>
          </div>
          <div class="buttons">
            {#each BUTTONS as b (b)}
              {@const target = targetOf(b)}
              <div class="button-row" class:pressed={firstController?.input.buttons.includes(b)}>
                <span>{t(`button.${b}` as Key)}</span>
                <select class:changed={target !== (DEFAULT_TARGETS[b] ?? "none")} value={target} onchange={(e) => setTarget(b, e.currentTarget.value as ButtonTarget)}>
                  {#each TARGETS as tg (tg)}
                    <option value={tg}>{t(`target.${tg}` as Key)}</option>
                  {/each}
                </select>
              </div>
            {/each}
          </div>
        </div>
      {:else if tab === "sticks"}
        {@render stickEditor(t("profiles.leftStick"), profile.mapping.left_stick, "left")}
        {@render stickEditor(t("profiles.rightStick"), profile.mapping.right_stick, "right")}
        <div class="card">
          <Toggle label={t("profiles.swapSticks")} bind:checked={profile.mapping.swap_sticks} onchange={save} />
        </div>
      {:else if tab === "triggers"}
        <div class="grid-triggers">
          {#each [["l2", t("profiles.l2")], ["r2", t("profiles.r2")]] as [key, title] (key)}
            {@const tc = key === "l2" ? profile.mapping.l2 : profile.mapping.r2}
            {@const live = key === "l2" ? firstController?.input.l2 : firstController?.input.r2}
            <div class="card stack">
              <h2>{title}</h2>
              {#if live !== undefined}
                <div class="meter">
                  <div style="width:{(live / 255) * 100}%"></div>
                  <span class="mark" style="left:{(tc.deadzone / 255) * 100}%"></span>
                  <span class="mark" style="left:{(tc.max / 255) * 100}%"></span>
                </div>
              {/if}
              <Slider label={t("profiles.triggerDeadzone")} bind:value={tc.deadzone} min={0} max={200} step={1} format={(v) => pct(v / 255)} onchange={save} />
              <Slider label={t("profiles.triggerMax")} bind:value={tc.max} min={50} max={255} step={1} format={(v) => pct(v / 255)} onchange={save} />
            </div>
          {/each}
        </div>
        <div class="card stack">
          <h2>{t("profiles.adaptive")}</h2>
          <span class="hint">{t("profiles.adaptive.hint")}</span>
          <div class="grid-triggers">
            <TriggerEffectEditor title="L2" effect={profile.left_trigger} onchange={(e) => { profile.left_trigger = e; save(); }} />
            <TriggerEffectEditor title="R2" effect={profile.right_trigger} onchange={(e) => { profile.right_trigger = e; save(); }} />
          </div>
        </div>
      {:else if tab === "vibration"}
        <div class="card stack">
          <h2>{t("profiles.rumble.title")}</h2>
          <Toggle label={t("profiles.rumble")} bind:checked={profile.rumble} onchange={save} />
          {#if profile.rumble}
            <Slider label={t("profiles.rumbleStrength")} bind:value={profile.rumble_strength} min={0} max={1} step={0.05} format={pct} onchange={save} />
          {/if}
        </div>
      {/if}
    </div>
  </div>
</section>

<style>
  .layout {
    display: grid;
    grid-template-columns: 236px 1fr;
    gap: 22px;
    align-items: start;
  }

  /* Profile list: stacked plates, the edited one lit in volt. */
  .list {
    position: sticky;
    top: calc(var(--sticky-top, 0px) + 16px);
    display: flex;
    flex-direction: column;
    gap: 5px;
    padding-left: 4px;
  }
  .list > button:not(.item) {
    justify-content: flex-start;
    color: var(--text-2);
  }
  .list > button:not(.item):hover {
    color: var(--text);
  }
  .list > .danger:not(:disabled):hover {
    color: var(--hot);
  }
  .list > .danger.armed,
  .list > .danger.armed:hover {
    --b-bg: var(--hot);
    --b-bg-hover: var(--hot);
    color: #fff;
  }
  .item {
    --b-bg: var(--ink-1);
    --b-bg-hover: var(--ink-2);
    --b-line: var(--line);
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 11px 14px;
    text-align: left;
  }
  .item.active {
    --b-bg: var(--volt);
    --b-bg-hover: var(--volt);
    --b-line: var(--volt);
    color: var(--volt-ink);
  }
  .item.active::before {
    box-shadow: 0 0 26px -8px var(--volt);
  }
  .idx {
    font-family: var(--font-mono);
    font-stretch: 80%;
    font-size: 10px;
    color: var(--text-3);
  }
  .item.active .idx {
    color: color-mix(in srgb, var(--volt-ink) 55%, transparent);
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 850;
    font-stretch: 68%;
    font-size: 18px;
    line-height: 1.05;
    text-transform: uppercase;
  }
  .meta {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-family: var(--font-mono);
    font-stretch: 80%;
    font-size: 9.5px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--text-3);
  }
  .item.active .meta {
    color: color-mix(in srgb, var(--volt-ink) 65%, transparent);
  }

  .editor {
    min-width: 0;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }
  .chip {
    position: relative;
    isolation: isolate;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 2px 4px 2px 12px;
    font-family: var(--font-mono);
    font-stretch: 85%;
    font-size: 12px;
  }
  .chip::before {
    content: "";
    position: absolute;
    inset: 0;
    z-index: -1;
    transform: skewX(var(--skew));
    background: var(--ink-3);
    border-left: 3px solid var(--volt);
  }
  .row input[type="text"] {
    flex: 1;
  }

  .buttons {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
    gap: 6px 22px;
  }
  .button-row {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 4px 4px 4px 14px;
    transition: background 0.12s;
  }
  .button-row::before {
    content: "";
    position: absolute;
    left: 2px;
    top: 7px;
    bottom: 7px;
    width: 4px;
    transform: skewX(var(--skew));
    background: var(--ink-4);
    transition: background 0.12s;
  }
  .button-row:hover {
    background: var(--ink-2);
  }
  /* Pressing the button on the controller shows which row it is. */
  .button-row.pressed {
    background: var(--volt-soft);
    transition: none;
  }
  .button-row.pressed::before {
    background: var(--volt);
    box-shadow: 0 0 10px var(--volt);
    transition: none;
  }
  .button-row select {
    width: 176px;
  }
  select.changed {
    color: var(--volt);
    border-bottom-color: var(--volt);
  }

  .stick-grid {
    display: grid;
    grid-template-columns: 176px 1fr;
    gap: 26px;
    align-items: start;
  }
  .inverts {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 20px;
  }
  .grid-triggers {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 18px;
  }
  .meter {
    position: relative;
    height: 12px;
    margin: 2px 4px;
    transform: skewX(var(--skew));
    background:
      repeating-linear-gradient(90deg, var(--line-2) 0 1px, transparent 1px 10%),
      var(--ink-3);
  }
  .meter > div {
    height: 100%;
    background: var(--volt);
    box-shadow: 0 0 12px var(--volt);
  }
  .mark {
    position: absolute;
    top: -5px;
    bottom: -5px;
    width: 2px;
    margin-left: -1px;
    background: var(--warn);
  }
  @media (max-width: 960px) {
    .layout {
      grid-template-columns: 190px 1fr;
      gap: 16px;
    }
    /* Room for the name. */
    .idx {
      display: none;
    }
  }
  @media (max-width: 760px) {
    .layout {
      grid-template-columns: 1fr;
    }
    .list {
      position: static;
    }
  }
</style>
