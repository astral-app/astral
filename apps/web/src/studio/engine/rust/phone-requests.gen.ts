import type { JsonObject, JsonValue } from '~/json';

import type * as PhoneSimulatorConnection from './phone-simulator-connection.gen';

export type Arrived = { leaving: Leaving; relayed: boolean; status: number; headers?: Record<string, string>; body_base64?: string; relay_answer?: string | null };

export type Ended = 'refused' | 'cut' | 'timeout' | 'cancelled' | 'lost';

export type Failed = { leaving: Leaving; relayed: boolean; why: Ended };

export type Leaving = { options: Options; network: PhoneSimulatorConnection.Network; signed_in: boolean; sample: boolean; held: boolean; roll: number; now_ms: number };

export type Next = { kind: 'send'; after_ms: number; request: Outgoing } | { kind: 'answer'; after_ms: number; answer: JsonValue; first_relayed: string | null };

export type Options = { url: string; method?: string | null; headers?: JsonObject; timeout_ms?: number | null };

export type Outgoing = { url: string; method: string; headers: Array<[string, string]>; sends_body: boolean; timeout_ms: number; relay: string | null };
