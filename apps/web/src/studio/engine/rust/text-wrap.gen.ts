export type Line = { pieces: Array<Piece>; start: number; width: number; height: number; left: number };

export type MeasuredText = { pieces: Array<[PieceKind, number, number]>; line: number; indent: number };

export type Piece = { text: string; x: number; width: number; run: number; ending: boolean; right_to_left: boolean };

export type PieceKind = 'word' | 'space' | 'break';
