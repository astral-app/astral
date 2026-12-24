import type { JsonValue } from '~/json';

import type * as MirrorSnapshot from './mirror-snapshot.gen';
import type * as PhoneRoutes from './phone-routes.gen';
import type * as PhoneSession from './phone-session.gen';
import type * as PhoneSimulatorConnection from './phone-simulator-connection.gen';

export type Frame = { tree: JsonValue; page: number; depth: number; route: string; motion: PhoneRoutes.Motion | null; taps: Array<number>; holds: Array<number>; activity: number };

export type Setup = { server?: MirrorSnapshot.Snapshot | null; me?: MirrorSnapshot.Person | null; me_id?: string | null; scene?: string | null; offset_minutes?: number; now_ms?: number; watch?: string | null; network?: PhoneSimulatorConnection.Network } & PhoneSession.Start;
