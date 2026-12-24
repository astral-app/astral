import type { JsonValue } from '~/json';
import type { ScreenNode } from '~/studio/engine/phone';
import type { PhoenixNode } from '~/studio/engine/preview';

/** What a screen reader is told about one node of the phone's screen, and whether the keyboard stops at it. */
export type Said = {
	role?: AriaRole;
	name?: string;
	hint?: string;
	hidden?: boolean;
	checked?: boolean;
	selected?: boolean;
	disabled?: boolean;
	expanded?: boolean;
	busy?: boolean;
	slider?: { value: number; steps: number };
	stop?: boolean;
	order?: number;
};

/** What a whole screen says, by node id. A node it does not name is covered by what is in front. */
export type Spoken = ReadonlyMap<number, Said>;

/** The nodes of a screen that answer a press or a hold. */
export type Answers = { taps: readonly number[]; holds: readonly number[] };

type AriaRole =
	| 'alert'
	| 'button'
	| 'checkbox'
	| 'dialog'
	| 'group'
	| 'heading'
	| 'img'
	| 'link'
	| 'menu'
	| 'menuitem'
	| 'progressbar'
	| 'radio'
	| 'radiogroup'
	| 'slider'
	| 'switch'
	| 'tab'
	| 'tablist'
	| 'toolbar';
type SpokenAttributes = Record<string, string | undefined> & { role?: AriaRole };
type Around = { stop: boolean; named: boolean };
type Presses = { all: ReadonlySet<number>; holds: ReadonlySet<number> };

const COVERED: Said = { hidden: true };
const SILENT_ROLES = new Set(['none', 'presentation', 'text', 'list', 'grid']);
const ARIA_ROLES: Record<string, AriaRole> = {
	adjustable: 'slider',
	alert: 'alert',
	button: 'button',
	checkbox: 'checkbox',
	header: 'heading',
	image: 'img',
	imagebutton: 'button',
	keyboardkey: 'button',
	link: 'link',
	menu: 'menu',
	menuitem: 'menuitem',
	progressbar: 'progressbar',
	radio: 'radio',
	radiogroup: 'radiogroup',
	summary: 'heading',
	switch: 'switch',
	tab: 'tab',
	tablist: 'tablist',
	togglebutton: 'checkbox',
	toolbar: 'toolbar',
};
const PRESSED_ROLES = new Set([
	'button',
	'checkbox',
	'link',
	'menuitem',
	'radio',
	'slider',
	'switch',
	'tab',
]);
const CHECKED_ROLES = new Set(['checkbox', 'radio', 'switch']);

function textOf(value: JsonValue | undefined): string {
	return typeof value === 'string' ? value.trim() : '';
}

function flagOf(value: JsonValue | undefined): boolean | undefined {
	return typeof value === 'boolean' ? value : undefined;
}

function isSilent({ props }: PhoenixNode): boolean {
	return props.accessibilityHidden === true || props.hidden === true;
}

function spanWords(spans: JsonValue | undefined): string {
	return Array.isArray(spans)
		? spans
				.map((span) =>
					span !== null && typeof span === 'object' && !Array.isArray(span)
						? span.text
						: '',
				)
				.filter((text) => typeof text === 'string')
				.join('')
		: '';
}

function ownWords({ props }: PhoenixNode): string {
	return textOf(props.accessibilityLabel) || textOf(props.text) || spanWords(props.spans).trim();
}

/**
 * The words a node says: its own label or text, else what is inside it, in order.
 * @param node The node.
 * @returns The words, empty when it says nothing.
 */
export function wordsIn(node: PhoenixNode): string {
	return isSilent(node)
		? ''
		: ownWords(node) || node.children.map(wordsIn).filter(Boolean).join(', ');
}

function isCover({ kind, props }: ScreenNode): boolean {
	return (
		kind === 'sheet' ||
		kind === 'popover' ||
		props.presentation === 'pageSheet' ||
		props.presentation === 'modal'
	);
}

function shownChildren(node: ScreenNode): ScreenNode[] {
	const { index } = node.props;

	return node.kind === 'navigator'
		? node.children
				.slice(0, typeof index === 'number' ? index + 1 : node.children.length)
				.slice(-1)
		: node.children;
}

function uncover(node: ScreenNode): { node: ScreenNode; covers: boolean } {
	const children = shownChildren(node).map(uncover);
	const covering = children.findLastIndex(({ covers }) => covers);

	return {
		node: {
			...node,
			children: children.slice(Math.max(covering, 0)).map((child) => child.node),
		},
		covers: covering !== -1 || isCover(node),
	};
}

function links(node: PhoenixNode): boolean {
	return Array.isArray(node.props.on) && node.props.on.includes('linkPress');
}

function givenRole({ props }: PhoenixNode): string {
	return textOf(props.role) || textOf(props.accessibilityRole);
}

function roleOf(node: ScreenNode, answers: boolean, named: boolean): AriaRole | undefined {
	const { kind, props } = node;
	const role = ARIA_ROLES[givenRole(node)];

	if (kind === 'slider') {
		return 'slider';
	}

	if (kind === 'input') {
		return undefined;
	}

	if (answers && !PRESSED_ROLES.has(role ?? '')) {
		return typeof props.accessibilityChecked === 'boolean' ? 'checkbox' : 'button';
	}

	if (role === 'button' && typeof props.accessibilityChecked === 'boolean') {
		return 'checkbox';
	}

	if (role || SILENT_ROLES.has(givenRole(node))) {
		return role;
	}

	if (isCover(node)) {
		return 'dialog';
	}

	if (!named || kind === 'text') {
		return undefined;
	}

	return kind === 'image' || kind === 'player' ? 'img' : 'group';
}

function sliderOf({ props }: ScreenNode): Said['slider'] {
	return { value: Number(props.value ?? 0), steps: Number(props.steps ?? 1) };
}

function hasPresses(node: ScreenNode, presses: Presses): boolean {
	return node.children.some(
		(child) =>
			presses.all.has(child.id) ||
			PRESSED_ROLES.has(ARIA_ROLES[givenRole(child)] ?? '') ||
			hasPresses(child, presses),
	);
}

function isBackdrop(node: ScreenNode, presses: Presses): boolean {
	return (
		!presses.holds.has(node.id) &&
		!givenRole(node) &&
		!textOf(node.props.accessibilityLabel) &&
		hasPresses(node, presses)
	);
}

function saidOf(node: ScreenNode, presses: Presses, around: Around): Said {
	const { kind, props } = node;
	const answers = presses.all.has(node.id) && !isBackdrop(node, presses);
	const label = textOf(props.accessibilityLabel);
	const role = roleOf(node, answers, label !== '');
	const stop = kind === 'input' || PRESSED_ROLES.has(role ?? '');
	const names = stop || role === 'heading';
	const name = kind === 'input' ? label || textOf(props.placeholder) : label;

	return {
		role,
		name: name || (names && kind !== 'input' ? wordsIn(node) : '') || undefined,
		hint: textOf(props.accessibilityHint) || undefined,
		hidden:
			(kind === 'text' && !stop && !links(node) && (around.stop || around.named)) ||
			undefined,
		checked: CHECKED_ROLES.has(role ?? '')
			? (flagOf(props.accessibilityChecked) ?? props.accessibilitySelected === true)
			: undefined,
		selected: flagOf(props.accessibilitySelected),
		disabled: flagOf(props.accessibilityDisabled),
		expanded: flagOf(props.accessibilityExpanded),
		busy: flagOf(props.accessibilityBusy),
		slider: role === 'slider' ? sliderOf(node) : undefined,
		stop: stop || undefined,
	};
}

function hush(node: ScreenNode, spoken: Map<number, Said>) {
	spoken.set(node.id, COVERED);

	for (const child of node.children) {
		hush(child, spoken);
	}
}

function listen(node: ScreenNode, presses: Presses, around: Around, spoken: Map<number, Said>) {
	if (isSilent(node)) {
		hush(node, spoken);

		return;
	}

	const said = saidOf(node, presses, around);
	const speaksForAll = said.name !== undefined && node.props.accessibilityKeepsChildren !== true;
	const within = {
		stop: around.stop || said.stop === true,
		named: around.named || (speaksForAll && said.role !== 'dialog'),
	};

	spoken.set(node.id, said.stop || links(node) ? { ...said, order: spoken.size } : said);

	for (const child of shownChildren(node)) {
		listen(child, presses, within, spoken);
	}
}

/**
 * Works out what a screen reader is told about a screen, from its node tree. Only the front page, sheet or menu speaks.
 * @param tree The screen's whole node tree.
 * @param answers The nodes that answer a press or a hold.
 * @returns What each node says.
 */
export function spokenOf(tree: ScreenNode, answers: Answers): Spoken {
	const spoken = new Map<number, Said>();
	const presses = {
		all: new Set([...answers.taps, ...answers.holds]),
		holds: new Set(answers.holds),
	};

	listen(uncover(tree).node, presses, { stop: false, named: false }, spoken);

	return spoken;
}

function flag(value: boolean | undefined): string | undefined {
	return value === undefined ? undefined : String(value);
}

/**
 * What a node says on a screen.
 * @param spoken What the whole screen says, when it speaks at all.
 * @param node The node an element draws.
 * @returns What it says, or undefined on a screen that does not speak.
 */
export function saidBy(
	spoken: Spoken | undefined,
	node: PhoenixNode | undefined,
): Said | undefined {
	const id = (node as Partial<ScreenNode> | undefined)?.id;

	return spoken && id !== undefined ? (spoken.get(id) ?? COVERED) : undefined;
}

/**
 * The attributes that tell a screen reader and the keyboard what a node says.
 * @param said What the node says.
 * @returns The attributes; the ones it does not need are undefined.
 */
export function spokenAttributes(said: Said | undefined): SpokenAttributes {
	const selects = said?.role === 'tab';
	const reads = said && !said.hidden;

	return {
		role: reads ? said.role : undefined,
		tabindex: said?.stop ? '-1' : undefined,
		'data-stop': said?.stop ? '' : undefined,
		'data-order': said?.order === undefined ? undefined : String(said.order),
		'aria-hidden': said?.hidden ? 'true' : undefined,
		'aria-label': said?.name,
		'aria-description': said?.hint,
		'aria-level': said?.role === 'heading' ? '2' : undefined,
		'aria-checked': flag(said?.checked),
		'aria-selected': selects ? flag(said.selected === true) : undefined,
		'aria-current':
			!selects && said?.checked === undefined && said?.selected ? 'true' : undefined,
		'aria-disabled': flag(said?.disabled),
		'aria-expanded': flag(said?.expanded),
		'aria-busy': flag(said?.busy),
		'aria-valuemin': said?.slider && '0',
		'aria-valuemax': said?.slider && String(said.slider.steps),
		'aria-valuenow': said?.slider && String(said.slider.value),
	};
}

/**
 * The same attributes for a text field, which the Tab key reaches by itself unless something covers it.
 * @param said What the field says.
 * @returns The attributes.
 */
export function spokenField(said: Said | undefined): SpokenAttributes {
	return { ...spokenAttributes(said), tabindex: said?.hidden ? '-1' : '0' };
}

type Piece = { text: string; link?: string };

/**
 * The pieces a text node reads out, with the links among them.
 * @param node The text node.
 * @returns The pieces, in order.
 */
export function piecesOf({ props }: PhoenixNode): Piece[] {
	const pieces = (Array.isArray(props.spans) ? props.spans : []).flatMap((span) =>
		span !== null && typeof span === 'object' && !Array.isArray(span)
			? [
					{
						text: typeof span.text === 'string' ? span.text : '',
						link: typeof span.link === 'string' ? span.link : undefined,
					},
				]
			: [],
	);
	const label = textOf(props.accessibilityLabel);

	return pieces.some(({ link }) => link !== undefined) || (!label && pieces.length > 0)
		? pieces
		: [{ text: label || textOf(props.text) }];
}

/**
 * The attributes of one piece of a text on a screen that speaks: a link is a stop of its own.
 * @param piece The piece.
 * @returns The attributes, none for plain words.
 */
export function pieceAttributes(piece: Piece | undefined): SpokenAttributes {
	return piece?.link === undefined
		? {}
		: { role: 'link', tabindex: '-1', 'data-stop': '', 'data-link': piece.link };
}
