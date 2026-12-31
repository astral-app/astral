import type { JsonValue } from '~/json';

import type * as PhoneInput from './phone-input.gen';
import type * as PhoneSimulatorObjects from './phone-simulator-objects.gen';

export type Again = { kind: 'press'; identifier: string; after: number; hold: boolean } | { kind: 'press_named'; label: string; hold: boolean } | { kind: 'type'; label: string; text: string } | { kind: 'submit'; label: string } | { kind: 'back' } | { kind: 'open'; route: string } | { kind: 'gateway'; event: JsonValue } | { kind: 'person'; command: JsonValue } | { kind: 'edit'; change: PhoneSimulatorObjects.ObjectChange } | { kind: 'undo_edit' } | { kind: 'system'; event: string } | { kind: 'slide'; identifier: string; value: number } | { kind: 'row'; identifier: string; twice: boolean } | { kind: 'link'; identifier: string; link: string; text: string } | { kind: 'dismiss' } | { kind: 'reply'; message: string } | { kind: 'condition'; input: PhoneInput.Input };

export type Compared = { text: string; left: string; right: string };

export type Question = { plugin: string; at: number; call: string } & Replay;

export type Replay = { deeds: Array<Again>; ends_there: boolean; missed: Array<string> };

export type Silence = { kind: 'failed'; message: string } | { kind: 'unregistered'; function: number | null; stop: Stop | null } | { kind: 'unheard'; event: string; types: Array<string>; heard: Array<string>; before: number } | { kind: 'unmatched'; prefix: string; wanted: string; found: Array<string>; nearest: string | null } | { kind: 'idle'; before: number } | { kind: 'ran'; times: number; stops: Array<Stop>; calls: Record<string, number>; error: string | null };

export type Stop = { times: number; line: number | null; text: string; side: boolean; compared: Array<Compared>; returned: number | null };
