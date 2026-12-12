<script lang="ts">
  import { onMount } from 'svelte';
  import Button from '../atoms/Button.svelte';
  import TextInput from '../atoms/TextInput.svelte';
  let { term, busy, notice, counter, onTerm, onFind, onClose }: { term: string; busy: boolean; notice: string; counter: string; onTerm: (value: string) => void; onFind: (direction: 'next' | 'previous') => void; onClose: () => void } = $props();
  let form: HTMLFormElement;
  onMount(() => form.querySelector('input')?.focus());
</script>
<form bind:this={form} class="finder" aria-label="Find cell values" onsubmit={(event) => { event.preventDefault(); onFind('next'); }}>
  <label>Find values
    <TextInput size="md" trailingOverlay --trailing-space={`${counter.length + 2}ch`} value={term} onkeydown={(event: KeyboardEvent) => { if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); onClose(); } else if (event.key === 'Enter' && event.shiftKey) { event.preventDefault(); onFind('previous'); } }} aria-label="Find cell values" placeholder="Search all rows…" oninput={(event: Event) => onTerm((event.currentTarget as HTMLInputElement).value)}>
      {#snippet trailing()}
        <span class="counter" aria-live={counter === 'No matches' ? 'off' : 'polite'}>{#key counter}<span class:changed={!!counter}>{counter}</span>{/key}</span>
      {/snippet}
    </TextInput>
  </label>
  <Button type="button" disabled={busy || !term} onclick={() => onFind('previous')}>Previous</Button>
  <Button type="submit" disabled={busy || !term}>Next</Button>
  <span role="status">{busy ? 'Searching…' : notice || 'All rows · visible columns · Enter for next'}</span>
  <Button type="button" variant="ghost" onclick={onClose}>Close</Button>
</form>
<style>
  .finder { display: flex; align-items: center; gap: 8px; padding: 10px 20px; border-bottom: 1px solid var(--line); background: var(--surface); }
  label { display: flex; align-items: center; gap: 10px; font-size: 13px; }
  span { flex: 1; font-size: 12px; color: var(--muted); }
  .counter { flex: none; white-space: nowrap; font-variant-numeric: tabular-nums; }
  .counter > span { display: inline-block; }
  .changed { animation: count-change 140ms cubic-bezier(0.16, 1, 0.3, 1); }
  @keyframes count-change { from { transform: translateY(2px); opacity: 0.6; } to { transform: translateY(0); opacity: 1; } }
  @media (prefers-reduced-motion: reduce) { .changed { animation: none; } }
</style>
