import type { JsonValue } from '~/json';

import type * as LuaBranches from './lua-branches.gen';
import type * as PhoneWeb from './phone-web.gen';

export type Attempt = { seed: number; deeds: Array<Deed> };

export type Crash = { failure: Failure; attempt: Attempt; trial: number };

export type Deed = { kind: 'gateway'; event: JsonValue } | { kind: 'say'; text: string } | { kind: 'setting'; key: string; value: JsonValue; free: boolean } | { kind: 'timer'; nth: number } | { kind: 'system'; event: string } | { kind: 'open'; route: string } | { kind: 'press'; label: string; after: number; hold: boolean } | { kind: 'type'; label: string; after: number; text: string } | { kind: 'link'; url: string } | { kind: 'sent'; op: number; data: JsonValue } | { kind: 'shown'; id: string; element: string } | { kind: 'restart' } | { kind: 'unstored' } | { kind: 'answer' } & PhoneWeb.WebAnswer;

export type Failure = { stage: string; message: string; chunk: string; line: number | null };

export type MissedWay = { chunk: string; line: number; text: string; side: boolean; compared: Array<[LuaBranches.Operand, LuaBranches.Operand]> };

export type Report = { trials: number; ways: number; taken: number; missed: Array<MissedWay>; crashes: Array<Crash>; unrepeated: Array<Crash> };
