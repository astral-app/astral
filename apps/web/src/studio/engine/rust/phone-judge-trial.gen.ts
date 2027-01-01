import type * as PhoneHuntEffect from './phone-hunt-effect.gen';
import type * as PhoneJudgeDay from './phone-judge-day.gen';
import type * as PhoneJudgeDeadTaps from './phone-judge-dead-taps.gen';
import type * as PhoneJudgeDrafts from './phone-judge-drafts.gen';
import type * as PhoneJudgeModes from './phone-judge-modes.gen';
import type * as PhoneJudgeOldInformation from './phone-judge-old-information.gen';

export type Trial = { kind: 'dead_taps'; patience_ms: number } | { kind: 'modes' } | { kind: 'day'; seed: number } | { kind: 'drafts' } | { kind: 'old_information' } | { kind: 'effect'; seed: number };

export type Tried = { kind: 'dead_taps' } & PhoneJudgeDeadTaps.DeadTaps | { kind: 'modes' } & PhoneJudgeModes.HiddenModes | { kind: 'day' } & PhoneJudgeDay.Day | { kind: 'drafts' } & PhoneJudgeDrafts.Drafts | { kind: 'old_information' } & PhoneJudgeOldInformation.OldInformation | { kind: 'effect' } & PhoneHuntEffect.Shown;
