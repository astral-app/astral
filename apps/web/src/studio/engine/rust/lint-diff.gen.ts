export type Change = 'same' | 'added' | 'removed';

export type Line = { change: Change; text: string };
