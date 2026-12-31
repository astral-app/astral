import type * as HandwritingDrawing from './handwriting-drawing.gen';

export type DrawnFont = { face: string; file: string };

export type FontRequest = { name: string; drawing: HandwritingDrawing.Drawing };
