import type { JsonObject, JsonValue } from '~/json';

const LONGEST_LINE = 160;
const CONTROL_ROLES = ['button', 'link', 'radio', 'switch', 'tab'];

function isObject(value: JsonValue | undefined): value is JsonObject {
	return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function list(value: JsonValue | undefined): JsonObject[] {
	return Array.isArray(value) ? value.filter(isObject) : [];
}

function words(props: JsonObject): string {
	const spans = list(props.spans)
		.map((span) => (typeof span.text === 'string' ? span.text : ''))
		.join('');
	const shown = [
		props.accessibilityLabel,
		props.text,
		spans,
		props.value,
		props.placeholder,
	].find((value) => typeof value === 'string' && value.trim() !== '');
	const flat = typeof shown === 'string' ? shown.trim().replaceAll(/\s+/g, ' ') : '';

	return flat.length > LONGEST_LINE ? `${flat.slice(0, LONGEST_LINE)}…` : flat;
}

function controlOf(node: JsonObject, props: JsonObject): string | undefined {
	if (node.kind === 'input' || node.kind === 'slider') {
		return node.kind;
	}

	if (typeof props.role === 'string' && CONTROL_ROLES.includes(props.role)) {
		return props.role;
	}

	return Array.isArray(props.on) && props.on.includes('press') ? 'button' : undefined;
}

function lineOf(control: string | undefined, said: string, props: JsonObject): string {
	const id = typeof props.accessibilityId === 'string' ? props.accessibilityId : '';
	const states = [
		props.accessibilityChecked === true && 'on',
		props.accessibilitySelected === true && 'selected',
		props.accessibilityDisabled === true && 'disabled',
	].filter(Boolean);

	return [
		control,
		said && JSON.stringify(said),
		control && id && `id ${id}`,
		states.length > 0 && `(${states.join(', ')})`,
	]
		.filter(Boolean)
		.join(' ');
}

function isCover({ kind, props }: JsonObject): boolean {
	const presentation = isObject(props) ? props.presentation : undefined;

	return kind === 'sheet' || presentation === 'pageSheet' || presentation === 'modal';
}

function currentPage({ kind, props, children }: JsonObject): JsonObject[] {
	const pages = list(children);

	if (kind !== 'navigator') {
		return pages;
	}

	const index = isObject(props) && typeof props.index === 'number' ? props.index : pages.length;

	return pages.slice(0, index + 1).slice(-1);
}

function uncover(node: JsonObject): { node: JsonObject; covers: boolean } {
	const children = currentPage(node).map(uncover);
	const covering = children.findLastIndex(({ covers }) => covers);

	return {
		node: {
			...node,
			children: children.slice(Math.max(covering, 0)).map((child) => child.node),
		},
		covers: covering !== -1 || isCover(node),
	};
}

/**
 * Drops what a page, sheet or modal on top of it covers, as `whizzler astral mcp` does.
 * @param tree The phone's whole node tree.
 * @returns The part in front.
 */
export function inFront(tree: JsonValue): JsonValue {
	return isObject(tree) ? uncover(tree).node : tree;
}

/**
 * Writes a phone's screen as lines a model reads: each text once, and each control with its id and state.
 * @param tree The screen's node tree.
 * @param within What the control around the tree says.
 * @returns The lines, top to bottom.
 */
export function screenLines(tree: JsonValue | undefined, within = ''): string[] {
	if (!isObject(tree)) {
		return [];
	}

	const props = isObject(tree.props) ? tree.props : {};

	if (props.accessibilityHidden === true) {
		return [];
	}

	const control = controlOf(tree, props);
	const said = control || tree.kind === 'text' ? words(props) : '';
	const isShown = control
		? said !== '' || typeof props.accessibilityId === 'string'
		: said !== '' && !within.includes(said);

	return [
		...(isShown ? [lineOf(control, said, props)] : []),
		...list(tree.children).flatMap((child) => screenLines(child, control ? said : within)),
	];
}
