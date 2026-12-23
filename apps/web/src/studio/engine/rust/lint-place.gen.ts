export type Placed = { source: string; offset: number; shared: boolean };

export type Want = { kind: 'number'; field: string; value: number } | { kind: 'edge'; edge: number; value: number };
