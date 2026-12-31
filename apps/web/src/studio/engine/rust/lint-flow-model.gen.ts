import type * as LintFlowText from './lint-flow-text.gen';

export type Branch = { label: string; block: string; end: number; inputs: Array<Input>; condition: FieldView | null; steps: Array<Step> };

export type Choice = { label: string; code: string };

export type FieldView = { pointer: string; label: string; control: string; text: string; parts: Array<LintFlowText.TextPart>; code: string; note: string; choices: Array<Choice>; fields: Array<FieldView>; missing: Array<Missing>; removable: boolean };

export type Flow = { lanes: Array<Lane> };

export type Input = { name: string; label: string; kind: string };

export type Lane = { pointer: string; kind: string; title: string; category: string; fields: Array<FieldView>; saved_as: string | null; branches: Array<Branch>; code: string };

export type Missing = { label: string; note: string; mode: string; pointer: string; lua: string };

export type ScopeValue = { label: string; code: string };

export type Step = { pointer: string; index: number; at: number; lines: [number, number]; checks: Array<number>; kind: string; title: string; category: string; summary: string; fields: Array<FieldView>; branches: Array<Branch>; values: Array<ScopeValue>; code: string };
