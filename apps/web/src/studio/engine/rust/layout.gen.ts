import type { JsonObject, JsonValue } from '~/json';

export type Frame = [number, number, number, number];

export type Piece = [PieceKind, number, number];

export type PieceKind = 'word' | 'space' | 'break';

export type Request = { tree: Tree; width: number; height?: number | null; texts?: Record<string, Text>; scale?: number | null; right_to_left?: boolean };

export type Text = { pieces: Array<Piece>; line: number; indent?: number };

export type Tree = { kind: string; props?: JsonObject; children?: Array<Tree> };
