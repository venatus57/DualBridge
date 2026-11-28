<script lang="ts" generics="T extends string">
  // A row of slanted plates; the chosen one is lit in volt.
  let {
    options,
    value,
    onchange,
    label = "",
    big = false,
  }: {
    options: { value: T; label: string }[];
    value: T;
    onchange: (v: T) => void;
    label?: string;
    /** Display type, for page-level tabs. */
    big?: boolean;
  } = $props();

  // Like a radio group: Tab reaches the chosen plate, the arrows move it.
  function keys(e: KeyboardEvent, i: number) {
    const step = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    const next = (i + step + options.length) % options.length;
    onchange(options[next].value);
    const plates = (e.currentTarget as HTMLElement).parentElement?.children;
    (plates?.[next] as HTMLElement | undefined)?.focus();
  }
</script>

<div class="seg" class:big role="radiogroup" aria-label={label}>
  {#each options as o, i (o.value)}
    <button
      type="button"
      role="radio"
      aria-checked={o.value === value}
      tabindex={o.value === value ? 0 : -1}
      class:active={o.value === value}
      onkeydown={(e) => keys(e, i)}
      onclick={() => onchange(o.value)}>{o.label}</button
    >
  {/each}
</div>

<style>
  .seg {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    padding-left: 3px;
  }
  button {
    --b-bg: var(--ink-2);
    --b-bg-hover: var(--ink-3);
    color: var(--text-2);
    padding: 7px 15px;
    font-size: 12.5px;
  }
  button:hover {
    color: var(--text);
  }
  button.active {
    --b-bg: var(--volt);
    --b-bg-hover: var(--volt);
    color: var(--volt-ink);
    font-weight: 800;
  }
  .big {
    gap: 6px;
  }
  .big button {
    padding: 9px 20px 8px;
    font-family: var(--font-display);
    font-style: italic;
    font-weight: 850;
    font-stretch: 66%;
    font-size: 17px;
    line-height: 1;
    letter-spacing: 0.02em;
    text-transform: uppercase;
  }
</style>
