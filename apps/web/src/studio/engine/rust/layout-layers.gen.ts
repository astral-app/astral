import type * as Layout from './layout.gen';

export type Heat = { cell: number; columns: number; paints: Array<number> };

export type Layers = { planes: Array<Array<number>>; paths: Array<string>; wasted: Array<Wasted>; overdraw: number; heat: Heat };

export type Waste = { kind: 'covered'; by: number } | { kind: 'clipped' } | { kind: 'off_screen' } | { kind: 'clear' };

export type Wasted = { shape: number; path: string; frame: Layout.Frame; why: Waste };
