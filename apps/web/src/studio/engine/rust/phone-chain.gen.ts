export type Chain = { steps: Array<Step>; more: number; origin: number | null };

export type Step = { depth: number; kind: string; text: string; at_ms: number | null; took_ms: number };
