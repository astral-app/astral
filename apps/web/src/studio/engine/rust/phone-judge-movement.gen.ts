export type Movement = { nodes: Array<number>; addon: string; call: string; offset: number | null; ways: Array<Way>; steps: number; lasted_ms: number };

export type Movements = { reduced: boolean; found: Array<Movement> };

export type Way = 'slides' | 'turns' | 'grows' | 'fades';
