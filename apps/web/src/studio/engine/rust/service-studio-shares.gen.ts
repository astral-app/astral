import type { JsonObject, JsonValue } from '~/json';

export type Share = { document: JsonObject; files: Array<string> };

export type Shared = { id: string; expires_at: number };

export type SharedAddon = { document: JsonObject; expires_at: number };
