import type { JsonValue } from '~/json';

import type * as PhoneJudgeStage from './phone-judge-stage.gen';

export type Action = 'type' | 'send' | 'reply' | 'edit';

export type HiddenMode = { key: string; usual: JsonValue; value: JsonValue; with: [string, JsonValue] | null; action: Action; sent_usually: Array<PhoneJudgeStage.Sent>; sent: Array<PhoneJudgeStage.Sent> };

export type HiddenModes = { done: boolean; settings: number; tried: number; found: Array<HiddenMode> };
