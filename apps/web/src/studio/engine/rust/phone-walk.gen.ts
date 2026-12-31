import type * as PhoneSilence from './phone-silence.gen';

export type Checked = { at: number; line: number; yes: number; no: number; value: string; compared: Array<PhoneSilence.Compared> };

export type Named = { name: string; value: string };

export type Ran = { at: number; runs: number };

export type Values = { line: number; values: Array<Named> };

export type Walk = { ran: Array<Ran>; checked: Array<Checked>; values: Array<Values>; error: string | null };

export type Way = { plugin: string } & PhoneSilence.Replay;
