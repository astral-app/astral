import type { JsonObject, JsonValue } from '~/json';

export type Collection = { id: string; updated: number; plugins: Array<Plugin> } & JsonObject;

export type Plugin = { id: string; updated: number } & JsonObject;

export type State = { collections: Array<Collection>; deleted: Record<string, number> };
