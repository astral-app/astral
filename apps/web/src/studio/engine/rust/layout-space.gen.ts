import type * as Layout from './layout.gen';

export type Clip = { frame: Layout.Frame; radii: [number, number, number, number]; hole: Hole | null };

export type Hole = { frame: Layout.Frame; radius: number };
