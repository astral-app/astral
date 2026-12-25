import type { JsonObject, JsonValue } from '~/json';

export type ColorMapping = { from: string; to: string };

export type Preview = { style: Record<string, string>; coverage: Record<string, string> };

export type PreviewRequest = { theme: Theme; tokens: Record<string, string> };

export type Surface = { color: string; saturation: number };

export type Surfaces = { backgrounds: Surface; text: Surface; accents: Surface };

export type Theme = { name: string; version: string; description: string; colors: Array<ColorMapping>; gradient: Array<string>; image: string; animation: string; opacity: number; tint: Tint; surfaces: Surfaces; radius: number; font: number; elements: Array<JsonObject>; extra: JsonObject };

export type Tint = { color: string; saturation: number; neutral: number };
