import type * as PhoneHunt from './phone-hunt.gen';
import type * as PhoneRefreshed from './phone-refreshed.gen';

export type Old = { element: string; property: string | null; shows: string; drawn_again: string; offset: number | null; deeds: Array<PhoneHunt.Deed>; changes_each_time: boolean; remedy: Remedy | null };

export type OldInformation = { done: boolean; screens: number; tried: number; found: Array<Old> };

export type Remedy = { kind: 'everything' } | { kind: 'only'; target: PhoneRefreshed.TargetKind; value: string };
