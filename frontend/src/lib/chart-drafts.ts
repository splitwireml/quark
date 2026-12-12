import { chartMeta } from './visualize.ts';
import type { AggregateMetric, BarLayout, ChartType, ColumnInfo, EncodingRole, MetricCardStyle, TimeGrain } from './types';

export const CHART_DRAFTS_STORAGE_KEY = 'quark.chart-drafts.v1';

export type ChartDraft = {
  columns: string[];
  chart: ChartType | null;
  metric?: AggregateMetric | null;
  roles?: Record<string, EncodingRole>;
  layout?: BarLayout | null;
  grain?: TimeGrain | null;
  formula?: { expression: string; label: string } | null;
  card?: MetricCardStyle;
};

/** Saved drafts by View id, from the stored JSON. Anything unreadable is dropped. */
export function readChartDrafts(raw: string | null): Record<string, ChartDraft> {
  try {
    const parsed: unknown = JSON.parse(raw ?? 'null');
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return {};
    return Object.fromEntries(Object.entries(parsed).filter(([, value]) => {
      if (!value || typeof value !== 'object' || Array.isArray(value)) return false;
      const draft = value as ChartDraft;
      if (!Array.isArray(draft.columns) || !draft.columns.every((name) => typeof name === 'string')
        || !(draft.chart === null || (typeof draft.chart === 'string' && Object.prototype.hasOwnProperty.call(chartMeta, draft.chart)))) return false;
      if (draft.metric != null && !['count', 'distinct', 'min', 'max', 'sum', 'avg', 'median', 'stddev'].includes(draft.metric)) return false;
      if (draft.layout != null && !['grouped', 'stacked', 'stacked100'].includes(draft.layout)) return false;
      if (draft.grain != null && !['hour', 'day', 'week', 'month', 'quarter', 'year'].includes(draft.grain)) return false;
      if (draft.roles != null && (typeof draft.roles !== 'object' || Array.isArray(draft.roles)
        || !Object.values(draft.roles).every((role) => ['category', 'value', 'x', 'y', 'group', 'size', 'color', 'pattern'].includes(role)))) return false;
      if (draft.formula != null && (typeof draft.formula !== 'object' || typeof draft.formula.expression !== 'string' || typeof draft.formula.label !== 'string')) return false;
      if (draft.card != null && (typeof draft.card !== 'object' || Array.isArray(draft.card)
        || (draft.card.align !== undefined && !['start', 'center', 'end'].includes(draft.card.align))
        || (draft.card.font !== undefined && !['sans', 'mono'].includes(draft.card.font))
        || (draft.card.size !== undefined && !['fit', 'sm', 'md', 'lg'].includes(draft.card.size)))) return false;
      return true;
    }));
  } catch { return {}; }
}

/** The saved columns, in their saved order, found in the View's columns; none if any saved column is gone. */
export function restoreChartColumns(draft: ChartDraft | undefined, available: ColumnInfo[]): ColumnInfo[] {
  const columns = draft?.columns.map((name) => available.find((column) => column.name === name)) ?? [];
  return columns.every((column): column is ColumnInfo => !!column) ? columns : [];
}
