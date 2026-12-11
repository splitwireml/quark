<script lang="ts">
  import Button from '../atoms/Button.svelte';
  import Checkbox from '../atoms/Checkbox.svelte';
  import Icon from '../atoms/Icon.svelte';
  import { dismissable } from '../../lib/dismiss';
  import type { ExportFormat, ExportOption, JsonLayout } from '../../lib/types';

  type Props = {
    open: boolean;
    current: ExportOption | null;
    options: ExportOption[];
    selectedKeys: string[];
    loading: boolean;
    exporting: boolean;
    error: string;
    /** The finished export's message; while set, the panel shows it in place of the formats. */
    saved: string;
    setFormat: (format: ExportFormat) => void;
    setJsonLayout: (layout: JsonLayout) => void;
    onToggle: (key: string, checked: boolean) => void;
    onExport: () => void;
    onClose: () => void;
  };

  let {
    open, current, options, selectedKeys, loading, exporting, error, saved,
    setFormat, setJsonLayout, onToggle, onExport, onClose
  }: Props = $props();

  // The panel holds one of two panes; choosing Excel deepens this surface
  // instead of replacing it, so the frame morphs and the pane cross-fades.
  let pane = $state<'root' | 'sheets' | 'json'>('root');
  let paneHeight = $state(0);
  let measured = $state(false);
  // True when the root pane follows a result, so it unfolds from that row instead of sliding back.
  let fromSaved = $state(false);

  let sources = $derived([...new Set(options.map((option) => option.source))]);
  let sheetCount = $derived(selectedKeys.length);
  let canExport = $derived(!!current && !loading && !exporting && sheetCount > 0);

  $effect(() => {
    if (open) return;
    pane = 'root';
    measured = false;
    fromSaved = false;
  });

  // The result answers for the whole surface; whatever pane it came from, it returns to the root.
  $effect(() => {
    if (!saved) return;
    pane = 'root';
    fromSaved = true;
  });

  // Height is animated, so the first measurement must land before transitions start.
  $effect(() => {
    if (!paneHeight || measured) return;
    const frame = requestAnimationFrame(() => measured = true);
    return () => cancelAnimationFrame(frame);
  });

  function openSheets() {
    setFormat('xlsx');
    pane = 'sheets';
  }

  function openJson() {
    setFormat('json');
    pane = 'json';
  }

  function backToRoot() {
    setFormat('csv');
    fromSaved = false;
    pane = 'root';
  }

  function exportNow(format: ExportFormat, layout?: JsonLayout) {
    setFormat(format);
    if (layout) setJsonLayout(layout);
    onExport();
  }

  function onDismiss(reason: 'escape' | 'outside') {
    if (exporting) return;
    if (saved) { onClose(); return; }
    if (reason === 'escape' && pane !== 'root') { backToRoot(); return; }
    onClose();
  }
</script>

{#if open}
  <div
    class="panel"
    class:wide={pane === 'sheets'}
    class:tall={pane === 'json'}
    class:measured
    use:dismissable={onDismiss}
    role="group"
    aria-label="Export"
    style:height={paneHeight ? `${paneHeight}px` : undefined}
  >
    <div class="pane" bind:clientHeight={paneHeight}>
      <!-- The clicked format answers in place: the panel morphs down to the result row. -->
      {#if saved}
        <div class="rows" data-pane="saved">
          <p class="row saved" role="status">
            <Icon name="download" size={14} />
            <span class="title">{saved}</span>
          </p>
        </div>
      {:else if pane === 'root'}
        <div class="rows" data-pane="root" class:from-saved={fromSaved}>
          <button type="button" class="row" onclick={() => exportNow('csv')} disabled={!current || exporting}>
            <Icon name="file" size={14} />
            <span class="text">
              <span class="title">{exporting ? 'Preparing CSV…' : 'CSV'}</span>
              <span class="sub">{current?.name ?? 'No result available'}</span>
            </span>
          </button>
          <button type="button" class="row" onclick={openSheets} disabled={!current || exporting} aria-expanded="false">
            <Icon name="grid" size={14} />
            <span class="text">
              <span class="title">Excel workbook</span>
              <span class="sub">Pick the Views to include</span>
            </span>
            <span class="chevron" aria-hidden="true"><Icon name="chevron" size={12} /></span>
          </button>
          <button type="button" class="row" onclick={() => exportNow('parquet')} disabled={!current || exporting}>
            <Icon name="database" size={14} />
            <span class="text">
              <span class="title">Parquet</span>
              <span class="sub">Typed columnar file</span>
            </span>
          </button>
          <button type="button" class="row" onclick={openJson} disabled={!current || exporting} aria-expanded="false">
            <Icon name="braces" size={14} />
            <span class="text">
              <span class="title">JSON</span>
              <span class="sub">Choose the shape</span>
            </span>
            <span class="chevron" aria-hidden="true"><Icon name="chevron" size={12} /></span>
          </button>
        </div>
      {:else if pane === 'json'}
        <div class="rows" data-pane="json">
          <button type="button" class="back" onclick={backToRoot} disabled={exporting}>
            <span class="chevron back-chevron" aria-hidden="true"><Icon name="chevron" size={12} /></span>
            JSON
          </button>
          <div class="shapes">
            <button type="button" class="row" onclick={() => exportNow('json', 'rows')} disabled={!current || exporting}>
              <Icon name="list" size={14} />
              <span class="text">
                <span class="title">One object per row</span>
                <span class="sub">[&#123; column: value &#125;, …]</span>
              </span>
            </button>
            <button type="button" class="row" onclick={() => exportNow('json', 'columns')} disabled={!current || exporting}>
              <Icon name="columns" size={14} />
              <span class="text">
                <span class="title">Columns as keys</span>
                <span class="sub">&#123; column: [values] &#125;</span>
              </span>
            </button>
          </div>
        </div>
      {:else}
        <div class="rows" data-pane="sheets">
          <button type="button" class="back" onclick={backToRoot} disabled={exporting}>
            <span class="chevron back-chevron" aria-hidden="true"><Icon name="chevron" size={12} /></span>
            Excel workbook
          </button>

          <div class="sheets" aria-busy={loading}>
            {#if current}
              <p class="group">This View</p>
              <Checkbox
                checked={selectedKeys.includes(current.key)} label={current.name} disabled={exporting}
                onchange={(checked) => onToggle(current.key, checked)}
              />
            {/if}
            {#if loading}
              <p class="state">Loading project Views…</p>
            {:else}
              {#each sources as source (source)}
                <p class="group">{source}</p>
                {#each options.filter((option) => option.source === source) as option (option.key)}
                  <Checkbox
                    checked={selectedKeys.includes(option.key)} label={option.name} disabled={exporting}
                    onchange={(checked) => onToggle(option.key, checked)}
                  />
                {/each}
              {/each}
              {#if options.length === 0}<p class="state">No other Views in this project.</p>{/if}
            {/if}
          </div>

          <div class="foot">
            <span class="count">{sheetCount} {sheetCount === 1 ? 'sheet' : 'sheets'}</span>
            <Button type="button" variant="primary" onclick={onExport} disabled={!canExport}>
              {exporting ? 'Exporting…' : 'Export'}
            </Button>
          </div>
        </div>
      {/if}

      {#if error}<p class="error" role="alert">{error}</p>{/if}
    </div>
  </div>
{/if}

<style>
  .panel {
    position: absolute;
    top: calc(100% + 6px);
    right: 0;
    /* Above the query condition bar (z-index 16), which it drops over. */
    z-index: 20;
    width: 244px;
    overflow: hidden;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-xl);
    background: var(--surface);
    box-shadow: var(--shadow-popover);
    transform-origin: top right;
    animation: panel-in 200ms cubic-bezier(0.32, 0.72, 0, 1);
  }
  /* Width and height only animate once the first pane has been measured,
     so the panel opens at its true size and morphs on the pane change. */
  .panel.measured { transition: height 260ms cubic-bezier(0.32, 0.72, 0, 1), width 260ms cubic-bezier(0.32, 0.72, 0, 1); }
  .panel.wide { width: 288px; }
  .panel.tall { width: 262px; }

  @keyframes panel-in {
    from { opacity: 0; transform: translateY(-6px) scale(0.96); }
    to { opacity: 1; transform: none; }
  }

  .pane { padding: 5px; }
  .rows { display: flex; flex-direction: column; gap: 2px; animation: pane-in 220ms cubic-bezier(0.32, 0.72, 0, 1); }
  .rows[data-pane='root'] { animation-name: pane-in-back; }
  .shapes { display: flex; flex-direction: column; gap: 2px; margin-top: 2px; padding-top: 4px; border-top: 1px solid var(--line-soft); }

  @keyframes pane-in { from { opacity: 0; transform: translateX(10px); } to { opacity: 1; transform: none; } }
  /* Back from the result, the choices unfold down out of its row while the frame grows. */
  .rows.from-saved { animation-name: unfold; animation-duration: 180ms; }
  @media (prefers-reduced-motion: reduce) { .rows.from-saved { animation: none; } }

  @keyframes unfold { from { opacity: 0; transform: translateY(-6px); } to { opacity: 1; transform: none; } }
  @keyframes pane-in-back { from { opacity: 0; transform: translateX(-8px); } to { opacity: 1; transform: none; } }

  .row {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    padding: 7px 8px;
    border: 0;
    border-radius: var(--radius-lg);
    background: transparent;
    color: var(--glyph);
    text-align: left;
    transition: background 120ms ease, color 120ms ease;
  }
  .row:hover:not(:disabled) { background: var(--surface-hover); color: var(--action); }
  .row:disabled { opacity: 0.5; }
  .saved { margin: 0; color: var(--action); }
  .saved .title { overflow-wrap: anywhere; }
  .text { display: flex; flex-direction: column; gap: 1px; min-width: 0; }
  .title { font-size: 12.5px; font-weight: 500; color: var(--ink); }
  .sub { font: 10.5px var(--font-mono); color: var(--faint); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .chevron { margin-left: auto; display: flex; color: var(--glyph); transition: transform 160ms cubic-bezier(0.32, 0.72, 0, 1); }
  .row:hover:not(:disabled) .chevron { transform: translateX(2px); }
  .back-chevron { margin-left: 0; transform: rotate(180deg); }
  .back:hover:not(:disabled) .back-chevron { transform: rotate(180deg) translateX(2px); }

  .back {
    display: flex;
    align-items: center;
    gap: 7px;
    width: 100%;
    padding: 6px 8px;
    border: 0;
    border-radius: var(--radius-lg);
    background: transparent;
    color: var(--muted);
    font-size: 11.5px;
    font-weight: 500;
    text-align: left;
  }
  .back:hover:not(:disabled) { background: var(--surface-hover); color: var(--ink); }

  .sheets {
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-height: 264px;
    overflow-y: auto;
    padding: 6px 8px 8px;
    margin-top: 2px;
    border-top: 1px solid var(--line-soft);
  }
  .group { margin: 4px 0 0; font: 10px var(--font-mono); letter-spacing: 0.06em; text-transform: uppercase; color: var(--faint); }
  .group:first-child { margin-top: 0; }
  .state { margin: 2px 0; font-size: 11.5px; color: var(--muted); }

  .foot { display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 8px 8px 4px; }
  .count { font: 10.5px var(--font-mono); color: var(--faint); }

  .error { margin: 6px 4px 2px; font-size: 11.5px; color: var(--error); }
</style>
