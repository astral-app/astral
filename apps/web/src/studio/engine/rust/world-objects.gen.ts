import type { JsonValue } from '~/json';

export type FieldChange = { to: 'value'; value: JsonValue } | { to: 'absent' };

export type Holds = 'text' | 'number' | 'digits' | 'switch' | 'color' | 'moment' | 'object' | 'list' | 'roles' | 'category' | 'channel' | 'person';

export type Object = { place: ObjectPlace; title: string; fields: Array<ObjectField> };

export type ObjectChoice = { value: string; label: string };

export type ObjectField = { name: string; holds: Holds; value: JsonValue; present: boolean; nullable: boolean; optional: boolean; locked: string | null; choices: Array<ObjectChoice> };

export type ObjectKind = 'message' | 'user' | 'member' | 'role' | 'channel' | 'guild';

export type ObjectPlace = { kind: ObjectKind; id: string; within: string };
