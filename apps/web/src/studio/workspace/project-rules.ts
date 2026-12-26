import wasm from '../../../../../target/studio/projects.wasm?url&inline';

import type { CloudState, OpenAddon, Project, SavedAddon, Worn } from './projects';
import type { JsonObject } from '~/json';
import type {
	Answering,
	Choice,
	Chosen,
	Conditions,
	Starting,
} from '~/studio/phone-conditions';

import type { StoredChange, StoredVersions } from './stored-change';

type Exports = {
	memory: WebAssembly.Memory;
	projects_alloc: (size: number) => number;
	projects_ask: (pointer: number, size: number) => number;
	projects_answer_length: () => number;
};

/** The projects as the page holds them. */
export type Held = {
	projects: Project[];
	open: OpenAddon | null;
	deleted: Record<string, number>;
	worn: Worn;
};
/** An addon's version that a newer one replaced, and whether this studio is the only one that still has it. */
export type Replaced = { addon: SavedAddon; unseen: boolean };
export type Adopted = Omit<Held, 'worn'> & { replaced: Replaced[] };
/** A project and its addons by id, in sidebar order. */
export type Shelf = { id: string; addons: string[] };

type Moved = { shelves: Shelf[]; id: string; before?: string };
type Rules = {
	read: { asked: { text: string }; answer: Held | null };
	write: { asked: { held: Held }; answer: string };
	cloud: { asked: Pick<Held, 'projects' | 'deleted'>; answer: CloudState };
	adopt: {
		asked: Omit<Held, 'worn'> & {
			theirs: CloudState;
			seen: Record<string, number[]>;
			synced?: Record<string, number>;
			now_ms: number;
		};
		answer: Adopted;
	};
	move_project: { asked: Moved; answer: Shelf[] | null };
	move_addon: { asked: Moved & { project: string }; answer: Shelf[] | null };
	keep_version: {
		asked: { versions: StoredVersions; addon: string; version: StoredVersions[string][number] };
		answer: StoredVersions;
	};
	change: {
		asked: { saved?: string; change: StoredChange; now_ms: number };
		answer: string | null;
	};
	phone_choose: { asked: { conditions: Conditions; choice: Choice }; answer: Chosen };
	phone_start: { asked: { conditions: Conditions }; answer: Starting };
	phone_answer: { asked: Answering; answer: JsonObject | null };
};

const encoder = new TextEncoder();
const decoder = new TextDecoder();
let loaded: Exports | undefined;

function rules(): Exports {
	loaded ??= new WebAssembly.Instance(
		new WebAssembly.Module(Uint8Array.fromBase64(wasm.slice(wasm.indexOf(',') + 1))),
	).exports as Exports;

	return loaded;
}

/**
 * Asks the rules of the studio's projects, which the account's service shares, and of its simulated phone: `crates/studio-projects`.
 * @param ask The question's name.
 * @param question What it is about.
 * @returns The answer.
 */
export function askRules<Ask extends keyof Rules>(
	ask: Ask,
	question: Rules[Ask]['asked'],
): Rules[Ask]['answer'] {
	const { memory, projects_alloc, projects_ask, projects_answer_length } = rules();
	const bytes = encoder.encode(JSON.stringify({ ask, ...question }));
	const asked = projects_alloc(bytes.length);

	new Uint8Array(memory.buffer, asked, bytes.length).set(bytes);

	const answered = projects_ask(asked, bytes.length);
	const { value, error } = JSON.parse(
		decoder.decode(new Uint8Array(memory.buffer, answered, projects_answer_length())),
	) as { value: Rules[Ask]['answer']; error?: string };

	if (error !== undefined) {
		throw new Error(`Failed to ask the studio's rules to ${ask}: ${error}`);
	}

	return value;
}
