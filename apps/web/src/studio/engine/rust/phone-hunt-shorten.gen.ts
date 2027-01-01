import type * as PhoneHunt from './phone-hunt.gen';

export type Shortened = { files: Record<string, string>; lines: number; lines_before: number; tries: number; done: boolean; failure: PhoneHunt.Failure };
