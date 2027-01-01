import type * as PhoneHunt from './phone-hunt.gen';
import type * as PhoneHuntPlace from './phone-hunt-place.gen';

export type Contrast = { kind: 'screen'; element: string; property: string | null; without: string; with: string; offset: number | null } | { kind: 'felt'; without: Array<string>; with: Array<string> } | { kind: 'sent'; without: Array<string>; with: Array<string> };

export type Effect = { attempt: PhoneHunt.Attempt; contrasts: Array<Contrast>; place: PhoneHuntPlace.Place };

export type Shown = { tries: number; found: Effect | null; done: boolean };
