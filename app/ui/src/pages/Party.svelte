<script lang="ts">
  import { untrack } from "svelte";
  import { api } from "../lib/api";
  import { contrastText, fromHex, toHex } from "../lib/color";
  import Icon from "../lib/components/Icon.svelte";
  import PageHeader from "../lib/components/PageHeader.svelte";
  import { t } from "../lib/i18n.svelte";
  import { teamName, teamOf } from "../lib/party";
  import { playerStyle } from "../lib/player";
  import { app, change, toast } from "../lib/store.svelte";
  import type { Party } from "../lib/types";

  // Party mode: players split into teams, each controller lit in its team's
  // color, and the score of the night.
  const party = $derived(app.settings.party);
  const players = $derived(app.controllers);
  const anyMember = $derived(players.some((c) => teamOf(party, c.identity) >= 0));
  const hasPro = $derived(players.some((c) => c.model === "switch_pro"));

  // The team ahead, if one is strictly ahead.
  const leader = $derived.by(() => {
    const best = Math.max(...party.teams.map((t) => t.wins));
    const top = party.teams.filter((t) => t.wins === best);
    return best > 0 && top.length === 1 ? party.teams.indexOf(top[0]) : -1;
  });

  const membersOf = (team: number) => players.filter((c) => teamOf(party, c.identity) === team);

  /** Saves a change made on a copy of the party settings. */
  function edit(f: (p: Party) => void) {
    const next = $state.snapshot(app.settings.party) as Party;
    f(next);
    return change(api.setParty(next));
  }

  async function shuffle() {
    if (await change(api.partyShuffle())) toast(t("party.shuffle.done"));
  }

  // The team that just won flashes for a moment.
  let celebrating = $state(-1);
  let celebrateTimer: ReturnType<typeof setTimeout> | undefined;
  async function win(team: number) {
    if (!(await change(api.partyWin(team)))) return;
    celebrating = team;
    clearTimeout(celebrateTimer);
    celebrateTimer = setTimeout(() => (celebrating = -1), 1400);
  }

  // Resetting the scores asks for a second click.
  let resetArmed = $state(false);
  let resetTimer: ReturnType<typeof setTimeout> | undefined;
  function resetScores() {
    if (!resetArmed) {
      resetArmed = true;
      clearTimeout(resetTimer);
      resetTimer = setTimeout(() => (resetArmed = false), 3500);
      return;
    }
    resetArmed = false;
    clearTimeout(resetTimer);
    change(api.resetPartyScores());
  }

  function setTeam(identity: string, team: number) {
    edit((p) => {
      if (team < 0) delete p.members[identity];
      else p.members[identity] = team;
    });
  }

  // The team color is saved shortly after the picker stops moving.
  let colorTimer: ReturnType<typeof setTimeout> | undefined;
  function setColor(team: number, hex: string) {
    app.settings.party.teams[team].color = fromHex(hex);
    clearTimeout(colorTimer);
    colorTimer = setTimeout(() => {
      edit(() => {});
    }, 150);
  }

  $effect(() => () => {
    untrack(() => {
      clearTimeout(celebrateTimer);
      clearTimeout(resetTimer);
      clearTimeout(colorTimer);
    });
  });
</script>

<section class="page">
  <PageHeader num={2} title={t("party.title")} subtitle={t("party.subtitle")}>
    <button
      class="mode"
      class:on={party.enabled}
      aria-pressed={party.enabled}
      title={t("party.on.hint")}
      onclick={() => edit((p) => (p.enabled = !p.enabled))}
    >
      <i aria-hidden="true"></i>
      {t("party.on")}
    </button>
    <button class="primary" disabled={players.length === 0} title={t("party.shuffle.hint")} onclick={shuffle}>
      <Icon name="shuffle" size={15} />
      {t("party.shuffle")}
    </button>
  </PageHeader>

  {#if !party.enabled}
    <p class="note">{t("party.off.hint")}</p>
  {/if}

  <div class="card stack">
    <div class="row head">
      <h2>{t("party.teams")}</h2>
      <div class="spacer"></div>
      <div class="count" role="radiogroup" aria-label={t("party.teamCount")}>
        <span class="tag">{t("party.teamCount")}</span>
        {#each [2, 3, 4] as n (n)}
          <button
            type="button"
            role="radio"
            aria-checked={party.teams.length === n}
            class:active={party.teams.length === n}
            onclick={() => change(api.setPartyTeamCount(n))}>{n}</button
          >
        {/each}
      </div>
      <button class="ghost reset" class:armed={resetArmed} onclick={resetScores}>
        {resetArmed ? t("party.resetScores.sure") : t("party.resetScores")}
      </button>
    </div>

    <div class="teams" style="--n:{party.teams.length}">
      {#each party.teams as team, i (i)}
        {@const hex = toHex(team.color)}
        {@const members = membersOf(i)}
        <article
          class="team"
          class:lead={leader === i}
          class:won={celebrating === i}
          class:dim={!party.enabled}
          style="--tc:{hex};--tc-ink:{contrastText(hex)}"
        >
          <header>
            <label class="swatch" title={hex}>
              <input type="color" value={hex} oninput={(e) => setColor(i, e.currentTarget.value)} aria-label={teamName(party, i)} />
            </label>
            <input
              class="name"
              type="text"
              maxlength="24"
              placeholder={teamName(party, i)}
              aria-label={t("party.team.name")}
              value={team.name}
              onchange={(e) => {
                const name = e.currentTarget.value;
                edit((p) => (p.teams[i].name = name));
              }}
              onkeydown={(e) => e.key === "Enter" && e.currentTarget.blur()}
            />
          </header>
          {#if leader === i}
            <span class="crown"><Icon name="trophy" size={12} />{t("party.leader")}</span>
          {/if}
          <div class="score">
            {#key team.wins}
              <b class="num">{team.wins}</b>
            {/key}
            <span class="tag">{t("party.wins")}</span>
          </div>
          <div class="buttons">
            <button class="win" title={t("party.win.hint")} onclick={() => win(i)}>
              <Icon name="trophy" size={15} />
              {t("party.win")}
            </button>
            <button
              class="ghost icon"
              disabled={team.wins === 0}
              title={t("party.unwin")}
              aria-label={t("party.unwin")}
              onclick={() => edit((p) => (p.teams[i].wins = Math.max(0, p.teams[i].wins - 1)))}
            >
              <Icon name="minus" size={15} />
            </button>
          </div>
          <ul class="members">
            {#each members as c (c.identity)}
              <li style={playerStyle(c)}><span class="p">P{c.slot}</span><span class="who">{c.name}</span></li>
            {:else}
              <li class="none">{t("party.noMembers")}</li>
            {/each}
          </ul>
        </article>
      {/each}
    </div>
  </div>

  <div class="card stack">
    <div class="row">
      <h2>{t("party.players")}</h2>
      <div class="spacer"></div>
      <button disabled={!anyMember} title={t("party.reveal.hint")} onclick={() => api.partyReveal()}>
        <Icon name="pulse" size={15} />
        {t("party.reveal")}
      </button>
    </div>
    <p class="hint">{t("party.players.hint")}</p>
    {#if players.length === 0}
      <p class="muted empty"><Icon name="users" size={16} /> {t("party.empty")}</p>
    {:else}
      <div class="roster">
        {#each players as c (c.identity)}
          {@const mine = teamOf(party, c.identity)}
          <div class="player" style={playerStyle(c)}>
            <span class="pnum">P{c.slot}</span>
            <div class="who">
              <b>{c.name}</b>
              <span class="hint">{c.model_name}</span>
            </div>
            <div class="spacer"></div>
            <div class="pick" role="radiogroup" aria-label={c.name}>
              <button type="button" role="radio" class="none" aria-checked={mine < 0} class:active={mine < 0} onclick={() => setTeam(c.identity, -1)}
                >{t("party.noTeam")}</button
              >
              {#each party.teams as team, i (i)}
                {@const hex = toHex(team.color)}
                <button
                  type="button"
                  role="radio"
                  aria-checked={mine === i}
                  class:active={mine === i}
                  style="--tc:{hex};--tc-ink:{contrastText(hex)}"
                  onclick={() => setTeam(c.identity, i)}>{teamName(party, i)}</button
                >
              {/each}
            </div>
          </div>
        {/each}
      </div>
    {/if}
    {#if hasPro}
      <p class="hint">{t("party.proNote")}</p>
    {/if}
  </div>
</section>

<style>
  /* Header switch, lit like the battery saver when on. */
  .mode i {
    width: 9px;
    height: 9px;
    transform: skewX(var(--skew));
    background: var(--text-3);
  }
  .mode.on {
    --b-bg: var(--volt);
    --b-bg-hover: var(--volt-2);
    color: var(--volt-ink);
    font-weight: 800;
  }
  .mode.on i {
    background: var(--volt-ink);
  }
  .mode.on::before {
    box-shadow: 0 0 24px -6px var(--volt);
  }

  .note {
    padding: 10px 16px;
    border-left: 3px solid var(--warn);
    background: color-mix(in srgb, var(--warn) 8%, var(--ink-1));
    color: var(--text-2);
    font-size: 13px;
  }

  .head {
    flex-wrap: wrap;
    gap: 12px 16px;
  }
  .count {
    display: flex;
    align-items: center;
    gap: 5px;
  }
  .count .tag {
    margin-right: 6px;
  }
  .count button {
    --b-bg: var(--ink-2);
    min-width: 40px;
    padding: 7px 12px;
    color: var(--text-2);
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 66%;
    font-size: 17px;
    line-height: 1;
  }
  .count button.active {
    --b-bg: var(--volt);
    --b-bg-hover: var(--volt);
    color: var(--volt-ink);
  }
  .reset.armed {
    color: var(--hot);
  }

  /* Teams ------------------------------------------------------------- */
  .teams {
    display: grid;
    grid-template-columns: repeat(var(--n), minmax(0, 1fr));
    gap: 14px;
  }
  .team {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 14px 16px 16px;
    background:
      linear-gradient(180deg, color-mix(in srgb, var(--tc) 16%, transparent), transparent 70%),
      var(--ink-2);
    border-top: 4px solid var(--tc);
    transition: opacity 0.3s;
  }
  .team.dim {
    opacity: 0.72;
  }
  .team.lead {
    box-shadow: 0 0 0 1px color-mix(in srgb, var(--tc) 60%, transparent), 0 0 40px -12px var(--tc);
  }
  .team.won {
    animation: won 1.3s ease-out;
  }
  header {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .swatch {
    position: relative;
    flex: none;
    width: 30px;
    height: 30px;
    cursor: pointer;
  }
  .swatch::before {
    content: "";
    position: absolute;
    inset: 0;
    transform: skewX(var(--skew));
    background: var(--tc);
    box-shadow: inset 0 0 0 1px rgba(255, 255, 255, 0.25), 0 0 18px -4px var(--tc);
  }
  .swatch:focus-within::before {
    box-shadow:
      0 0 0 2px var(--ink-0),
      0 0 0 4px var(--volt);
  }
  .swatch input {
    position: absolute;
    inset: 0;
    opacity: 0;
    cursor: pointer;
  }
  .name {
    flex: 1;
    min-width: 0;
    background-color: transparent;
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 64%;
    font-size: 22px;
    line-height: 1.1;
    text-transform: uppercase;
    padding: 4px 6px;
  }
  .name::placeholder {
    color: var(--text);
    opacity: 1;
  }
  .crown {
    position: absolute;
    top: -14px;
    right: 12px;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 3px 9px;
    background: var(--tc);
    color: var(--tc-ink);
    font-family: var(--font-mono);
    font-stretch: 80%;
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    transform: skewX(var(--skew));
  }
  .score {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  .score .num {
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 62%;
    font-size: 76px;
    line-height: 0.9;
    color: var(--tc);
    text-shadow: 0 0 30px color-mix(in srgb, var(--tc) 45%, transparent);
    animation: pop 0.45s var(--ease-punch);
  }
  .buttons {
    display: flex;
    gap: 6px;
  }
  .win {
    --b-bg: var(--tc);
    --b-bg-hover: color-mix(in srgb, var(--tc) 85%, #fff);
    flex: 1;
    justify-content: center;
    color: var(--tc-ink);
    font-weight: 800;
  }
  .win:hover::before {
    box-shadow: 0 0 24px -6px var(--tc);
  }
  .members {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .members li {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    font-size: 13px;
  }
  .members .p {
    flex: none;
    padding: 1px 6px;
    background: var(--pc);
    color: var(--pc-ink);
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 64%;
    font-size: 13px;
    transform: skewX(var(--skew));
  }
  .members .who {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .members .none {
    color: var(--text-3);
  }

  /* Players ------------------------------------------------------------ */
  .empty {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .roster {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .player {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px 14px;
    padding: 10px 14px;
    background: var(--ink-2);
    border-left: 3px solid var(--pc);
  }
  .pnum {
    padding: 3px 9px;
    background: var(--pc);
    color: var(--pc-ink);
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 900;
    font-stretch: 64%;
    font-size: 18px;
    line-height: 1;
    transform: skewX(var(--skew));
  }
  .who {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }
  .pick {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }
  .pick button {
    --b-bg: var(--ink-3);
    padding: 7px 13px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .pick button:not(.none)::after {
    content: "";
    position: absolute;
    left: 6px;
    right: 6px;
    bottom: 3px;
    height: 2px;
    background: var(--tc);
  }
  .pick button.active {
    --b-bg: var(--tc, var(--paper-2));
    --b-bg-hover: var(--tc, var(--paper-2));
    color: var(--tc-ink, var(--ink-0));
    font-weight: 800;
  }
  .pick button.active::after {
    display: none;
  }

  @keyframes pop {
    from {
      transform: scale(1.5);
      opacity: 0.3;
    }
  }
  @keyframes won {
    0%,
    40% {
      box-shadow:
        0 0 0 2px var(--tc),
        0 0 60px -6px var(--tc);
    }
  }
  @media (max-width: 1000px) {
    .teams {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
