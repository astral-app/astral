import type { JsonObject, JsonValue } from '~/json';

import type { NetworkName } from './engine/network-profiles';
import type { Happened } from './engine/phone';
import type { ToolName } from './engine/pluto';
import type { ScreenShape } from './phone-size';
import type { PhonePlatform } from './session';
import type { CrowdChoice } from './world-seed';

import { computerWantsLessMotion } from './sim/less-motion';

/** What the simulated phone is set to. `crates/studio-projects/src/conditions.rs` has the rules. */
export type Conditions = {
	network: NetworkName;
	held: boolean;
	chaos: number | null;
	busy: boolean;
	push: boolean;
	second: boolean;
	still: boolean;
	crowd: CrowdChoice | null;
	roles: string[] | null;
	theme: string;
	locale: string;
	zone: string;
	platform: PhonePlatform;
	shape: ScreenShape;
	scene: string;
	api: string | null;
};

/** One choice someone made in the studio. */
export type Choice =
	| { set: 'network'; network: NetworkName }
	| { set: 'held'; held: boolean }
	| { set: 'chaos'; seed: number | null }
	| { set: 'busy'; on: boolean }
	| { set: 'push'; on: boolean }
	| { set: 'second'; second: boolean }
	| { set: 'still'; still: boolean }
	| { set: 'crowd'; crowd: CrowdChoice | null }
	| { set: 'roles'; roles: string[] | null }
	| { set: 'theme'; theme: string; choice: string }
	| { set: 'locale'; locale: string }
	| { set: 'zone'; zone: string }
	| { set: 'platform'; platform: PhonePlatform }
	| { set: 'shape'; shape: ScreenShape }
	| { set: 'scene'; scene: string }
	| { set: 'api'; api: string | null };

/** Something to do with a running phone. */
export type Act =
	| { act: 'happen'; input: Happened }
	| { act: 'tool'; name: ToolName; input: JsonObject };

export type Chosen = { conditions: Conditions; acts: Act[]; restarts: boolean };

/** What a phone starts with, and what it is told once it runs. */
export type Starting = {
	network: NetworkName;
	scene: string | null;
	api: string | null;
	device: JsonObject;
	acts: Act[];
};

/** What the phone asked its owner, and the answer. */
export type Answering = { question: JsonValue; answer: JsonObject | null };

/** @returns How a phone is set before anybody changes it. */
export function usualConditions(): Conditions {
	return {
		network: 'online',
		held: false,
		chaos: null,
		busy: false,
		push: true,
		second: false,
		still: computerWantsLessMotion(),
		crowd: null,
		roles: null,
		theme: 'dark',
		locale: 'en-US',
		zone: Intl.DateTimeFormat().resolvedOptions().timeZone,
		platform: 'ios',
		shape: 'portrait',
		scene: '',
		api: null,
	};
}
