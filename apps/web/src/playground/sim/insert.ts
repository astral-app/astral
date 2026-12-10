import { css, list, quad, type InsertSpec } from './report';

export type Press = (action: string, value?: number) => void;

export type Group = { kind: 'group'; style: InsertSpec; frame?: InsertSpec; members: InsertSpec[] };

export type Placed = { kind: 'single'; spec: InsertSpec } | Group;

export type Leaf = 'text' | 'image' | 'slider' | 'placeholder' | null;

const AXIS: Record<string, string> = {
	start: 'flex-start',
	center: 'center',
	end: 'flex-end',
	stretch: 'stretch',
};
const PLACEHOLDERS = new Set(['player', 'lottie', 'native', 'hscroll']);

/**
 * Names the kind of leaf a node draws, or null for a view that holds children.
 * @param spec The node.
 * @returns The leaf kind.
 */
export function leafOf(spec: InsertSpec): Leaf {
	if (spec.type === 'text' || spec.type === 'image' || spec.type === 'slider') {
		return spec.type;
	}

	if (spec.type && PLACEHOLDERS.has(spec.type)) {
		return 'placeholder';
	}

	if (spec.children === undefined && spec.text !== undefined) {
		return 'text';
	}

	return spec.children === undefined && spec.icon !== undefined ? 'image' : null;
}

/**
 * Builds the inline style of a view node from its layout fields.
 * @param spec The node.
 * @param row Whether its children run in a row.
 * @returns The CSS declarations.
 */
export function viewStyle(spec: InsertSpec, row: boolean): string {
	const padding = quad(spec.padding);
	const margin = quad(spec.margin);
	const rules: (string | false)[] = [
		'display:flex',
		`flex-direction:${row ? 'row' : 'column'}`,
		Boolean(spec.justify) && `justify-content:${AXIS[spec.justify ?? ''] ?? spec.justify}`,
		Boolean(spec.align) && `align-items:${AXIS[spec.align ?? ''] ?? spec.align}`,
		Boolean(padding) && `padding:${padding}`,
		Boolean(margin) && `margin:${margin}`,
		spec.background !== undefined && `background:${css(spec.background)}`,
		spec.radius !== undefined &&
			`border-radius:${spec.radius === 'surface' ? '12px' : `${spec.radius}px`}`,
		spec.width !== undefined && `width:${spec.width}px`,
		spec.height !== undefined && `height:${spec.height}px`,
		Boolean(spec.fill) && 'align-self:stretch',
		Boolean(spec.fill && row) && 'width:100%',
		Boolean(spec.fixed) && 'flex-shrink:0',
		Boolean(spec.grow) && 'flex-grow:1',
		Boolean(spec.pulse) &&
			`animation:phone-pulse ${spec.pulse}ms ease-in-out ${spec.pulse_delay ?? 0}ms infinite`,
	];

	return rules.filter(Boolean).join(';');
}

/**
 * Builds the inline style of a text node.
 * @param spec The node.
 * @returns The CSS declarations.
 */
export function textStyle(spec: InsertSpec): string {
	const margin = quad(spec.margin);
	const rules: (string | false)[] = [
		spec.color !== undefined && `color:${css(spec.color)}`,
		Boolean(spec.size) && `font-size:${spec.size}px`,
		Boolean(spec.bold) && 'font-weight:600',
		Boolean(spec.weight) && `font-weight:${spec.weight}`,
		spec.font === 'monospace' && 'font-family:var(--mono)',
		Boolean(spec.max_lines) && `-webkit-line-clamp:${spec.max_lines}`,
		Boolean(margin) && `margin:${margin}`,
	];

	return rules.filter(Boolean).join(';');
}

/**
 * Gathers nodes that share a group into one view, keeping the order each group first appears in.
 * @param specs The nodes.
 * @returns Single nodes and groups.
 */
export function placed(specs: InsertSpec[] | undefined): Placed[] {
	const result: Placed[] = [];
	const groups = new Map<string, Group>();

	for (const spec of list(specs)) {
		if (!spec?.group) {
			result.push({ kind: 'single', spec });
			continue;
		}

		let group = groups.get(spec.group);

		if (!group) {
			group = {
				kind: 'group',
				style: spec.group_style ?? {},
				frame: spec.group_frame,
				members: [],
			};
			groups.set(spec.group, group);
			result.push(group);
		}

		const { group: _group, group_style: _style, group_frame: _frame, ...rest } = spec;

		group.members.push(rest);
	}

	return result;
}
