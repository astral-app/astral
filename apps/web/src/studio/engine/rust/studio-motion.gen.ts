export type Motion = { from: Numbers; to: Numbers; spring: Numbers };

export type MotionCall = { line: number; what: string; arrives: boolean; motion: Motion; computed: Array<string> };

export type MotionEdit = { source: string; call: number; motion: Motion };

export type Numbers = Record<string, number>;
