import type { PhoenixNode } from '~/playground/engine/preview';

import logo from '../../../../../packages/assets/logo.svg';

export const ASTRAL_ROW_ID = 'settings.row.astral';

const ACCOUNT_HEADER = 'Account Settings';
const ROW_RADIUS = 12;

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

function relabelRow(row: PhoenixNode): PhoenixNode {
	const label =
		typeof row.props.accessibilityLabel === 'string' ? row.props.accessibilityLabel : '';
	const renamed = retitle(row, label, 'astral');
	const [content, ...rest] = renamed.children;
	const [icon, ...details] = content?.children ?? [];
	const { tint: _tint, ...iconProps } = icon?.props ?? {};
	const astralIcon: PhoenixNode | undefined = icon && {
		...icon,
		props: { ...iconProps, uri: logo },
	};

	return {
		...renamed,
		props: {
			...renamed.props,
			accessibilityLabel: 'astral',
			accessibilityId: ASTRAL_ROW_ID,
			radiusBottomLeft: ROW_RADIUS,
			radiusBottomRight: ROW_RADIUS,
		},
		children: content
			? [{ ...content, children: astralIcon ? [astralIcon, ...details] : details }, ...rest]
			: rest,
	};
}

function astralSection(account: PhoenixNode): PhoenixNode | undefined {
	const [header, card] = account.children;
	const firstRow = card?.children[0];

	if (!header || !card || !firstRow) {
		return undefined;
	}

	return {
		...account,
		children: [
			retitle(header, ACCOUNT_HEADER, 'astral'),
			{ ...card, children: [relabelRow(firstRow)] },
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
 * @returns The screen with an astral row whose id is {@link ASTRAL_ROW_ID}.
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
