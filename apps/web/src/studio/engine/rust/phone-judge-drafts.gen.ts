import type * as PhoneHunt from './phone-hunt.gen';

export type Draft = { label: string; deeds: Array<PhoneHunt.Deed>; offset: number | null; outcomes: Array<Survived> };

export type Drafts = { done: boolean; fields: number; found: Array<Draft> };

export type Interruption = 'swiped' | 'away' | 'called' | 'offline' | 'restarted';

export type Survived = { interruption: Interruption; kept: boolean | null };
