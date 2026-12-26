import type { JsonValue } from '~/json';

import type * as LuaHostSharedData from './lua-host-shared-data.gen';

export type Order = { request: number; owner: string; function: string; arguments: JsonValue; shared: Array<LuaHostSharedData.SharedTable> };
