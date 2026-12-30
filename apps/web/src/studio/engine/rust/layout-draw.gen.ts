import type * as Layout from './layout.gen';
import type * as LayoutSpace from './layout-space.gen';

export type Chip = { height: number | null; radius: number };

export type Drawing = { shapes: Array<Shape>; scrollers: Array<Scroller>; targets: Array<Target> };

export type Emoji = { size: number; width: number };

export type Fit = 'cover' | 'contain' | 'stretch';

export type Gradient = { angle: number; stops: Array<Stop> };

export type Label = { text: string; runs: Array<Run>; color: [number, number, number, number]; size: number; weight: number; line_height: number | null; max_lines: number | null; indent: number; align: string };

export type Run = { text: string; color: [number, number, number, number] | null; weight: number | null; scale: number; italic: boolean; underline: boolean; strike: boolean; monospace: boolean; background: [number, number, number, number] | null; chip: Chip | null; advance: number | null; emoji: Emoji | null; image: RunImage | null };

export type RunImage = { uri: string; size: number | null; tint: [number, number, number, number] | null };

export type Scroller = { path: string; parent: number | null; order: number; viewport: Layout.Frame; clip: LayoutSpace.Clip | null; offset: [number, number]; max: [number, number] };

export type Shape = { frame: Layout.Frame; rotation: number; fill: [number, number, number, number]; radii: [number, number, number, number]; border: number; border_sides: [boolean, boolean, boolean, boolean]; border_color: [number, number, number, number]; blur: number; label: Label | null; image: string | null; fit: Fit; opacity: number; tint: [number, number, number, number] | null; gradient: Gradient | null; clip: LayoutSpace.Clip | null; scroller: number | null; field: string | null; hole: boolean };

export type Sheet = { frame: Layout.Frame; radii: [number, number, number, number]; dim: [number, number, number, number] | null };

export type Stop = { at: number; color: [number, number, number, number] };

export type Target = { path: string; id: string | null; scroller: number | null; order: number; frame: Layout.Frame; slop: [number, number, number, number]; input: boolean; media: boolean; reading: boolean; unseen: boolean; scrim: boolean; sheet: Sheet | null };
