export type Emoji = { size: number; width: number };

export type Label = { runs?: Array<Run>; size: number; weight: number; line_height?: number | null; max_lines?: number | null; indent?: number; align?: string };

export type Picture = { size?: number | null };

export type Run = { text?: string; weight?: number | null; scale?: number; italic?: boolean; monospace?: boolean; advance?: number | null; emoji?: Emoji | null; image?: Picture | null };
