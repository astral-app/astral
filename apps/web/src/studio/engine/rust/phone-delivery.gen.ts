import type { JsonValue } from '~/json';

import type * as PhoneSimulator from './phone-simulator.gen';

export type Delivery = { frames: Array<PhoneSimulator.Frame>; requests: Array<JsonValue>; effects: Array<JsonValue>; pictures: Array<string>; next: number | null };
