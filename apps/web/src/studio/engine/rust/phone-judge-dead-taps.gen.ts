import type * as PhoneHunt from './phone-hunt.gen';
import type * as PhoneJudgeStage from './phone-judge-stage.gen';

export type DeadTap = { label: string; deeds: Array<PhoneHunt.Deed>; offset: number | null; line: string | null; waited_ms: number; sent: Array<PhoneJudgeStage.Sent>; repeated: Array<PhoneJudgeStage.Sent> };

export type DeadTaps = { done: boolean; buttons: number; tried: number; found: Array<DeadTap> };
