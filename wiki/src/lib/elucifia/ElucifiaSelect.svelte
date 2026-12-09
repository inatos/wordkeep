<script lang="ts">
  import { comboNav } from '../combo';
  import Icon from './ElucifiaIcons.svelte';

  type Option = { value: string; label: string };
  let {
    value = $bindable(''),
    options = [],
    label = '',
    up = false,
    ariaLabel = 'Choose',
    title = '',
    startOpen = false,
    onchange,
  }: {
    value?: string;
    options?: Array<string | Option>;
    label?: string;
    up?: boolean;
    ariaLabel?: string;
    title?: string;
    startOpen?: boolean;
    onchange?: (value: string) => void;
  } = $props();

  let open = $state(startOpen);
  let query = $state('');
  let highlight = $state(0);
  let box: HTMLInputElement | null = $state(null);
  let rootEl: HTMLDivElement | null = $state(null);
  let faceEl: HTMLButtonElement | null = $state(null);
  let popStyle = $state('');

  const items = $derived(
    options.map((option) => (typeof option === 'string' ? { value: option, label: option } : option)),
  );
  const shown = $derived(
    items.filter((option) => {
      const q = query.trim().toLowerCase();
      if (!q) return true;
      return option.label.toLowerCase().includes(q) || option.value.toLowerCase().includes(q);
    }),
  );
  const current = $derived(items.find((option) => option.value === value));

  function placePop() {
    if (!faceEl) {
      popStyle = '';
      return;
    }
    const rect = faceEl.getBoundingClientRect();
    const width = Math.min(Math.max(rect.width, 240), Math.min(416, window.innerWidth - 16));
    if (up) {
      const right = Math.max(8, window.innerWidth - rect.right);
      const bottom = Math.max(8, window.innerHeight - rect.top + 8);
      const maxH = Math.max(140, Math.min(320, rect.top - 16));
      popStyle = `position:fixed;z-index:80;left:auto;right:${right}px;top:auto;bottom:${bottom}px;width:${width}px;min-width:${width}px;max-width:${width}px;max-height:${maxH}px;`;
    } else {
      const left = Math.min(rect.left, window.innerWidth - width - 8);
      const maxH = Math.max(140, Math.min(320, window.innerHeight - rect.bottom - 16));
      popStyle = `position:fixed;z-index:80;left:${Math.max(8, left)}px;right:auto;top:${rect.bottom + 6}px;bottom:auto;width:${width}px;min-width:${width}px;max-width:${width}px;max-height:${maxH}px;`;
    }
  }

  function toggle() {
    open = !open;
    query = '';
    highlight = Math.max(0, shown.findIndex((option) => option.value === value));
    if (open) placePop();
    queueMicrotask(() => box?.focus());
  }

  function pick(next: string) {
    value = next;
    open = false;
    query = '';
    onchange?.(next);
  }

  function onKey(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      open = false;
      event.stopPropagation();
      return;
    }
    const nav = comboNav(event, { open: true, highlight, count: shown.length });
    if (!nav) return;
    highlight = nav.highlight;
    if (nav.choose != null) {
      const option = shown[nav.choose];
      if (option) pick(option.value);
    }
    if (nav.close) open = false;
  }

  function onWindowPointerDown(event: PointerEvent) {
    if (!open || !rootEl) return;
    const target = event.target;
    if (target instanceof Node && rootEl.contains(target)) return;
    open = false;
    query = '';
  }

  function onWindowKey(event: KeyboardEvent) {
    if (!open) return;
    if (event.key === 'Escape') {
      open = false;
      query = '';
    }
  }

  function onWindowReposition() {
    if (open) placePop();
  }
</script>

<svelte:window
  onpointerdown={onWindowPointerDown}
  onkeydown={onWindowKey}
  onresize={onWindowReposition}
  onscroll={onWindowReposition}
/>

<div class="combo" class:up bind:this={rootEl}>
  {#if label}<span class="label">{label}</span>{/if}
  <button
    type="button"
    class="face"
    bind:this={faceEl}
    aria-label={ariaLabel}
    title={title || ariaLabel}
    aria-expanded={open}
    onclick={toggle}
  >
    <span>{current?.label || value || 'Choose'}</span>
    <Icon name="search" size="0.8rem" />
  </button>
  {#if open}
    <div class="pop" style={popStyle}>
      <input bind:this={box} bind:value={query} placeholder="Search" aria-label={`Search ${ariaLabel}`} onkeydown={onKey} />
      <ul role="listbox">
        {#each shown as option, index (option.value)}
          <li>
            <button
              type="button"
              class:on={option.value === value || index === highlight}
              onmouseenter={() => (highlight = index)}
              onclick={() => pick(option.value)}
            >
              {#if option.value === value}<Icon name="check" size="0.75rem" />{/if}
              {option.label}
            </button>
          </li>
        {:else}
          <li class="empty">No match</li>
        {/each}
      </ul>
    </div>
  {/if}
</div>

<style>
  .combo { position: relative; display: grid; gap: 0.2rem; min-width: 8rem; }
  .label { color: #a894ab; font-size: 0.75rem; }
  .face, input, .pop button {
    border: 1px solid rgba(201, 111, 208, 0.45);
    background: rgba(13, 9, 18, 0.84);
    color: #fff4e8;
    border-radius: 0.7rem;
  }
  .face { display: flex; align-items: center; justify-content: space-between; gap: 0.4rem; padding: 0.35rem 0.55rem; cursor: pointer; }
  .pop {
    position: absolute;
    z-index: 40;
    left: 0;
    right: 0;
    top: calc(100% + 0.25rem);
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    padding: 0.45rem;
    background: rgba(18, 12, 24, 0.96);
    border: 1px solid rgba(201, 111, 208, 0.55);
    border-radius: 0.8rem;
    box-shadow: 0 14px 34px rgba(0, 0, 0, 0.65);
    min-width: max(100%, 15rem);
    max-width: min(26rem, calc(100vw - 2rem));
    box-sizing: border-box;
    overflow: hidden;
  }
  input { flex: 0 0 auto; padding: 0.35rem 0.5rem; width: 100%; box-sizing: border-box; }
  ul {
    list-style: none;
    margin: 0;
    padding: 0 0 0.15rem;
    flex: 1 1 auto;
    min-height: 0;
    overflow-y: auto;
    overscroll-behavior: contain;
  }
  li:last-child { padding-bottom: 0.1rem; }
  .pop button { display: flex; align-items: center; gap: 0.3rem; width: 100%; text-align: left; padding: 0.3rem 0.45rem; }
  .pop button.on { border-color: #ff8c42; color: #ff8c42; }
  .empty { color: #a894ab; padding: 0.3rem; }
</style>
