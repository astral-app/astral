export type Outcome = { block: number; problem: string | null };

export type Progress = { at: number; done: Array<Outcome>; playing: boolean };
