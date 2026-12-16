import type { PhoenixNode } from '~/playground/engine/preview';

import logo from '../../../../../packages/assets/logo-simple.svg';

export const ASTRAL_ROW_ID = 'settings.row.astral';
export const PLUGINS_ROW_ID = 'settings.row.astral.plugins';

const ACCOUNT_HEADER = 'Account Settings';

type AstralRow = { id: string; title: string; icon: string };

const ASTRAL_ROWS: AstralRow[] = [
	{ id: ASTRAL_ROW_ID, title: 'astral', icon: logo },
	{ id: PLUGINS_ROW_ID, title: 'plugins', icon: 'res://ic_mana_puzzle_piece' },
	{ id: 'settings.row.astral.design', title: 'design', icon: 'res://ic_mana_paint_palette' },
	{ id: 'settings.row.astral.marketplace', title: 'marketplace', icon: 'res://ic_mana_shop' },
	{ id: 'settings.row.astral.updates', title: 'updates', icon: 'res://ic_mana_download' },
];

function hasText(node: PhoenixNode, text: string): boolean {
	return node.kind === 'text' && node.props.text === text;
}

function retitle(node: PhoenixNode, from: string, to: string): PhoenixNode {
	return {
		...node,
		props: hasText(node, from) ? { ...node.props, text: to } : node.props,
		children: node.children.map((child) => retitle(child, from, to)),
	};
}

function rowLike(row: PhoenixNode, { id, title, icon }: AstralRow): PhoenixNode {
	const label =
		typeof row.props.accessibilityLabel === 'string' ? row.props.accessibilityLabel : '';
	const { radiusTopLeft: _left, radiusTopRight: _right, ...props } = row.props;
	const [content, ...rest] = retitle(row, label, title).children;
	const [image, ...details] = content?.children ?? [];
	const children =
		content && image
			? [
					{
						...content,
						children: [{ ...image, props: { ...image.props, uri: icon } }, ...details],
					},
					...rest,
				]
			: rest;

	return {
		...row,
		props: { ...props, accessibilityLabel: title, accessibilityId: id },
		children,
	};
}

function astralSection(account: PhoenixNode): PhoenixNode | undefined {
	const [header, card] = account.children;
	const [firstRow, divider] = card?.children ?? [];

	if (!header || !card || !firstRow || !divider) {
		return undefined;
	}

	return {
		...account,
		children: [
			retitle(header, ACCOUNT_HEADER, 'astral'),
			{
				...card,
				children: ASTRAL_ROWS.flatMap((row, index) =>
					index === 0 ? [rowLike(firstRow, row)] : [divider, rowLike(firstRow, row)],
				),
			},
		],
	};
}

function isAccountSection(node: PhoenixNode): boolean {
	return node.children[0] !== undefined && hasText(node.children[0], ACCOUNT_HEADER);
}

/**
 * Adds astral's section above Discord's Account Settings, built from Discord's own section so it matches.
 * astral draws this section natively on a device, so a wire capture of the Settings screen never holds it.
 * @param tree The captured Settings screen.
 * @returns The screen with astral's rows, in the order a device lists them.
 */
export function withAstralSection(tree: PhoenixNode): PhoenixNode {
	const index = tree.children.findIndex(isAccountSection);
	const account = tree.children[index];
	const section = account && astralSection(account);

	if (section) {
		return { ...tree, children: tree.children.toSpliced(index, 0, section) };
	}

	return { ...tree, children: tree.children.map(withAstralSection) };
}
