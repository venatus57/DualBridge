<script lang="ts">
  let {
    label,
    checked = $bindable(),
    hint = "",
    disabled = false,
    onchange,
  }: {
    label: string;
    checked: boolean;
    hint?: string;
    disabled?: boolean;
    onchange?: (v: boolean) => void;
  } = $props();
</script>

<label class="toggle" class:disabled>
  <span class="text">
    <span class="name">{label}</span>
    {#if hint}<span class="hint">{hint}</span>{/if}
  </span>
  <input type="checkbox" role="switch" bind:checked {disabled} onchange={() => onchange?.(checked)} />
  <span class="switch" aria-hidden="true"><span class="knob"></span></span>
</label>

<style>
  .toggle {
    position: relative;
    display: flex;
    align-items: center;
    gap: 16px;
    cursor: pointer;
  }
  .toggle.disabled {
    opacity: 0.45;
    cursor: default;
  }
  .text {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .name {
    font-weight: 550;
  }
  input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
  }
  /* A slanted track with a block that slides across. */
  .switch {
    flex: none;
    position: relative;
    width: 48px;
    height: 22px;
    margin-right: 4px;
  }
  .switch::before {
    content: "";
    position: absolute;
    inset: 0;
    transform: skewX(var(--skew));
    background: var(--ink-3);
    border: 1px solid var(--line-2);
    transition:
      background 0.15s,
      border-color 0.15s,
      box-shadow 0.2s;
  }
  .knob {
    position: absolute;
    top: 4px;
    left: 5px;
    width: 15px;
    height: 14px;
    transform: skewX(var(--skew));
    background: var(--text-3);
    transition:
      transform 0.25s var(--ease-punch),
      background 0.15s;
  }
  .toggle:not(.disabled):hover .knob {
    background: var(--text-2);
  }
  input:checked + .switch::before {
    background: var(--volt);
    border-color: var(--volt);
    box-shadow: 0 0 20px -6px var(--volt);
  }
  input:checked + .switch .knob {
    transform: translateX(23px) skewX(var(--skew));
    background: var(--volt-ink);
  }
  input:focus-visible + .switch::before {
    box-shadow:
      0 0 0 2px var(--ink-0),
      0 0 0 4px var(--volt);
  }
</style>
