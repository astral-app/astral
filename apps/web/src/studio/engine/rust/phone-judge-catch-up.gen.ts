export type CatchUp = { messages: number; swipes: number; swipes_before: number; shown: number; shown_before: number; taller: Array<Taller> };

export type Taller = { addon: string; call: string; offset: number | null; messages: number; points: number; nodes: Array<number> };
