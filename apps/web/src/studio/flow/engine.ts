import { engine } from '~/studio/engine/engine';
import type { Edit } from '~/studio/engine/rust/lint-flow-edit.gen';
import type { Choice, Input, ScopeValue } from '~/studio/engine/rust/lint-flow-model.gen';
import type {
	Group as PaletteGroup,
	Item as PaletteItem,
} from '~/studio/engine/rust/lint-flow-palette.gen';
import type { TextPart } from '~/studio/engine/rust/lint-flow-text.gen';

export type { Choice, Edit, Input, PaletteGroup, PaletteItem, ScopeValue };

export type Missing = {
	label: string;
	note: string;
	mode: 'field' | 'argument' | 'set' | 'unwrap';
	pointer: string;
	lua: string;
};
export type Control =
	| 'text'
	| 'number'
	| 'toggle'
	| 'choice'
	| 'color'
	| 'value'
	| 'name'
	| 'group'
	| 'builder'
	| 'compare'
	| 'logic'
	| 'not'
	| 'operator'
	| 'absent'
	| 'flag'
	| 'steps';
export type FieldView = {
	pointer: string;
	label: string;
	control: Control;
	text: string;
	parts: TextPart[];
	code: string;
	note: string;
	choices: Choice[];
	fields: FieldView[];
	missing: Missing[];
	removable: boolean;
};
export type Branch = {
	label: string;
	block: string;
	end: number;
	inputs: Input[];
	condition: FieldView | null;
	steps: Step[];
};
export type Step = {
	pointer: string;
	index: number;
	at: number;
	lines: [number, number];
	checks: number[];
	kind: string;
	title: string;
	category: string;
	summary: string;
	fields: FieldView[];
	branches: Branch[];
	values: ScopeValue[];
	code: string;
};
export type Lane = {
	pointer: string;
	kind: 'setup' | 'trigger' | 'reusable';
	title: string;
	category: string;
	fields: FieldView[];
	saved_as: string | null;
	branches: Branch[];
	code: string;
};
export type Flow = { lanes: Lane[] };
/**
 * Reads a plugin into the lanes and steps the Flow editor draws.
 * @param source The plugin source.
 * @returns The flow.
 */
export function readFlow(source: string): Flow {
	return engine.tool('flow_read', source) as Flow;
}

/**
 * Applies Flow edits to a plugin source.
 * @param source The plugin source.
 * @param edits The edits, in order.
 * @returns The edited source.
 */
export function applyEdits(source: string, edits: Edit[]): string {
	return engine.tool('flow_apply', { source, edits });
}

let cachedPalette: PaletteGroup[] | undefined;

/**
 * Lists the steps the Flow editor offers, grouped by category, read once from the engine.
 * @returns The palette.
 */
export function flowPalette(): PaletteGroup[] {
	cachedPalette ??= engine.tool('flow_palette', null);

	return cachedPalette;
}

/**
 * Turns a missing field or argument into the edit that adds it.
 * @param missing What the step lacks.
 * @returns The edit.
 */
export function missingEdit(missing: Missing): Edit {
	switch (missing.mode) {
		case 'field':
			return { op: 'field', pointer: missing.pointer, lua: missing.lua };
		case 'argument':
			return { op: 'argument', pointer: missing.pointer, lua: missing.lua };
		case 'unwrap':
			return { op: 'unwrap', pointer: missing.pointer };
		case 'set':
			return { op: 'set', pointer: missing.pointer, lua: missing.lua };
	}
}

/**
 * Strips the trailing value segment from a field pointer.
 * @param pointer The field pointer.
 * @returns The pointer of the table entry that holds it.
 */
export function parentEntry(pointer: string): string {
	return pointer.replace(/\/value$/, '');
}

const CATEGORY_COLORS: Record<string, string> = {
	Start: '#3ba55c',
	Logic: '#f0b232',
	Screen: '#5865f2',
	Discord: '#7289da',
	Messages: '#00a8fc',
	Settings: '#949cf7',
	Events: '#eb459e',
	Commands: '#e67e22',
	Time: '#1abc9c',
	Storage: '#9b59b6',
	Network: '#2ecc71',
	Data: '#95a5a6',
	Media: '#e91e63',
	Reusable: '#57f287',
	Lua: '#6d6f78',
	More: '#80848e',
};

/**
 * Picks the accent colour for a palette category.
 * @param category The category name.
 * @returns A CSS colour.
 */
export function categoryColor(category: string): string {
	return CATEGORY_COLORS[category] ?? CATEGORY_COLORS.More;
}
