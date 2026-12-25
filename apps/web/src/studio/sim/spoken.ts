import type { JsonValue } from '~/json';
import type { ScreenNode } from '~/studio/engine/phone';
import type { PhoenixNode } from '~/studio/engine/preview';
import type { Role, Said, Spoken } from '~/studio/engine/rust/phone-spoken.gen';

export type { Spoken };

type SpokenAttributes = Record<string, string | undefined> & { role?: Role };

const COVERED: Said = { hidden: true };

function textOf(value: JsonValue | undefined): string {
	return typeof value === 'string' ? value.trim() : '';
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

	return spoken && id !== undefined ? (spoken[id] ?? COVERED) : undefined;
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
