import type * as LuaPins from './lua-pins.gen';
import type * as PhoneWalk from './phone-walk.gen';

export type Made = { returned: Array<LuaPins.Returned>; values: Array<PhoneWalk.Values>; error: string | null; state: Record<string, string>; calls: Record<string, number>; reached_by: string | null };

export type Pinned = { plugin: string; target: LuaPins.Target; arguments: Array<LuaPins.Argument>; is_shared: boolean };
