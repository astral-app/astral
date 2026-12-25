export type BaseTheme = 'light' | 'dark';

export type GradientPreset = { id: string; name: string; theme: BaseTheme; angle: number; midpoint: number; colors: Array<string>; positions: Array<number> };

export type Palette = { tokens: Record<string, string>; raw: Record<string, string> };

export type PaletteRequest = { raw: string; semantic: string; phoenix: string; theme: string; gradient?: GradientPreset | null };
