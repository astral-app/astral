export type Refreshed = { asked: number; changed: number; named: Array<string>; smaller: Smaller | null };

export type Smaller = { kind: TargetKind; value: string; asked: number };

export type TargetKind = 'message' | 'user' | 'element';
