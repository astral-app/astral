export type FieldRequest = { weight: number; italic: boolean; glyph: number };

export type GlyphField = { width: number; height: number; left: number; top: number; em: number; field: Array<number> };

export type GlyphRequest = { text: string; weight: number; italic: boolean; size: number };

export type ShapedGlyph = { glyph: number; x: number; y: number };

export type ShapedPiece = { face: string; glyphs: Array<ShapedGlyph>; ascent: number; descent: number };
