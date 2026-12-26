import type { JsonValue } from '~/json';

import type * as PhoneRefreshed from './phone-refreshed.gen';
import type * as PhoneRoutes from './phone-routes.gen';
import type * as PhoneSpoken from './phone-spoken.gen';

export type Cause = { kind: 'start' } | { kind: 'tap'; label: string; control: Control | null } | { kind: 'hold'; label: string; control: Control | null } | { kind: 'type'; label: string; text: string } | { kind: 'slide'; label: string; value: number } | { kind: 'open'; route: string } | { kind: 'back'; control: Control | null } | { kind: 'reply' } | { kind: 'submit' } | { kind: 'dismiss' } | { kind: 'gateway'; event: string } | { kind: 'person'; name: string; deed: string } | { kind: 'addon'; route: string } | { kind: 'condition'; name: string } | { kind: 'phone' };

export type Control = { identifier: string; after: number };

export type Difference = 'added' | 'changed' | 'removed';

export type Listed = { id: number; at: number | null; cause: Cause; told: Array<JsonValue>; activity: number; route: string | null; changed: number };

export type Look = { frame: PastFrame; changes: Array<NodeChange>; count: number; refreshed: PhoneRefreshed.Refreshed | null };

export type NodeChange = { kind: Difference; node: number; label: string; props?: Record<string, [JsonValue, JsonValue]> };

export type PastFrame = { tree: JsonValue; page: number; depth: number; route: string; motion: PhoneRoutes.Motion | null; taps: Array<number>; holds: Array<number>; spoken: PhoneSpoken.Spoken };
