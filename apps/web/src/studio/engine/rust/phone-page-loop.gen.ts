import type { JsonValue } from '~/json';

import type * as PhoneSimulator from './phone-simulator.gen';

export type Painter = { fresh_pictures: boolean; taken?: boolean | null };

export type Shown = { way: Way; frames: Array<PhoneSimulator.Frame> };

export type Turn = { requests: Array<JsonValue>; effects: Array<JsonValue>; pictures: Array<string>; shows: boolean; wake_ms: number | null; save_ms: number | null };

export type Way = 'shared' | 'message';
