import type * as PhoneBridgeLog from './phone-bridge-log.gen';
import type * as PhoneSilence from './phone-silence.gen';

export type Added = { anchors: Array<string>; parts: Array<Part>; answers: Array<PhoneBridgeLog.LastAnswer> };

export type AnsweredDifferently = { call: string; left: string; right: string };

export type Difference = { anchor: string; left: Part | null; right: Part | null; call: AnsweredDifferently | null };

export type Part = { anchor: string; kind: string; text: string; label: string; pressable: boolean };

export type Step = { deed: PhoneSilence.Again; label: string };
