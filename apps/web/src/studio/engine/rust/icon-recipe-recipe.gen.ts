export type Fill = { from: string; to?: string | null; angle?: number };

export type Inside = { color: string };

export type Recipe = { fill: Fill; thicker?: number | null; pixels?: number | null; inside?: Inside | null; shadow?: Shadow | null };

export type Shadow = { color: string; x?: number; y?: number; blur?: number };
