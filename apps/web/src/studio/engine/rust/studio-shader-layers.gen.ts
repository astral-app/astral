export type Blend = 'over' | 'add' | 'screen' | 'multiply';

export type Choices = { most: number; kinds: Array<Kind> };

export type Kind = { kind: string; label: string; sliders: Array<Slider>; blend: Blend };

export type Layer = { kind: string; values: Array<number>; colors: [number, number]; strength: number; blend: Blend; code: string };

export type Slider = { label: string; min: number; max: number; start: number };
