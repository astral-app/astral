import type { JsonValue } from '~/json';

export type By = { addon: string; way: string };

export type Change = { property: string; from: JsonValue; to: JsonValue; by: Array<By> };

export type Placed = { addon: string; offset: number; node: number; nodes: Array<number> };

export type Step = { node: number; kind: JsonValue; identifier: string | null; added: boolean; by: Array<By>; changes: Array<Change> };

export type Why = { target: string | null; placed: Placed | null; steps: Array<Step> };
