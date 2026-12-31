export type Drawing = { pen: number; bold: number; letters: Record<string, Array<Stroke>> };

export type Stroke = Array<number>;
