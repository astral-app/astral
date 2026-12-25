export type Edited = { value: string; caret: number };

export type Hints = { suggestions: Array<Suggestion>; starts_sentence: boolean };

export type Key = { kind: KeyKind; label: string; value: string; width: number };

export type KeyKind = 'char' | 'shift' | 'delete' | 'space' | 'return' | 'layer';

export type Keyboard = { height: number; suggestion_bar: number; layers: Layers; emoji: Array<string> };

export type KeyboardRequest = { platform: Platform };

export type Layers = { letters: Array<Array<Key>>; numbers: Array<Array<Key>>; emoji: Array<Array<Key>> };

export type Platform = 'ios' | 'android';

export type Press = { does: Pressing; text?: string; value: string; start: number; end: number };

export type Pressing = 'type' | 'delete' | 'finish' | 'pick';

export type Suggestion = { label: string; word: string; best: boolean };
