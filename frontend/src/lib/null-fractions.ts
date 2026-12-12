import type { ColumnInfo, NullFractionsResponse, QueryResponse, SqlQueryRequest } from './types';

type FractionRequest = Pick<SqlQueryRequest, 'sql' | 'filters' | 'sorts' | 'dedupe_columns'> & Partial<Pick<SqlQueryRequest, 'page' | 'page_size'>> & { targetNodeId?: string };

export function isNullFractionPending(column: ColumnInfo): boolean {
  return column.null_fraction === null;
}

export function nullFractionsKey(request: FractionRequest): string {
  const { targetNodeId, sql, filters, sorts, dedupe_columns } = request;
  return JSON.stringify({ targetNodeId, sql, filters, sorts, dedupe_columns });
}

export function mergeNullFractions(page: QueryResponse, followUp: NullFractionsResponse, askedKey: string, currentKey: string): QueryResponse {
  if (askedKey !== currentKey) return page;
  const fractions = new Map(followUp.columns.map((column) => [column.name, column.null_fraction]));
  return {
    ...page,
    columns: page.columns.map((column) => isNullFractionPending(column) && fractions.has(column.name)
      ? { ...column, null_fraction: fractions.get(column.name)! }
      : column),
  };
}

export function columnsAtNullFraction(columns: ColumnInfo[], fraction: number): ColumnInfo[] {
  return columns.filter((column) => column.null_fraction !== null && column.null_fraction >= fraction);
}
