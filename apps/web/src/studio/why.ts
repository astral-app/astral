import type * as rust from './engine/rust/phone-why.gen';

/** An addon and the call it used, or a theme. */
export type WhySource = rust.By;
export type WhyChange = rust.Change;
/** A node an addon added, or whose properties differ from what Discord drew. */
export type WhyStep = Omit<rust.Step, 'kind'> & { kind: string };
/** Why a node looks as it does, and the accessibility id an insert or patch would target there. */
export type Why = Omit<rust.Why, 'steps'> & { steps: WhyStep[] };
/** The table in an addon's code that made a node, by its byte offset, and every node on screen it made. */
export type PlacedNode = rust.Placed;
