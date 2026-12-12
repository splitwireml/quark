import type { AggregateCount } from './types';

export function formatCount(value: AggregateCount, locale?: string): string {
  if (typeof value === 'string') {
    return /^-?\d+$/.test(value) ? BigInt(value).toLocaleString(locale, { useGrouping: true }) : value;
  }
  return value.toLocaleString(locale, { useGrouping: true });
}

export function pageInputWidth(totalPages: number): string {
  return `calc(${Math.max(5, String(totalPages).length)}ch + 18px)`;
}
