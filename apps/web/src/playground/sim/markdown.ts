import type { World } from './report';

export type Token = {
	kind: 'text' | 'strong' | 'underline' | 'code' | 'emphasis' | 'mention';
	text: string;
};

const PATTERN = /(\*\*[^*]+\*\*|`[^`]+`|<@!?\d+>|\*[^*]+\*|__[^_]+__)/g;

function mention(token: string, world: World | undefined): string {
	const user = world?.users?.[token.replace(/\D/g, '')];

	return `@${user?.global_name ?? user?.username ?? 'unknown'}`;
}

function tokenOf(token: string, world: World | undefined): Token {
	if (token.startsWith('**')) {
		return { kind: 'strong', text: token.slice(2, -2) };
	}

	if (token.startsWith('__')) {
		return { kind: 'underline', text: token.slice(2, -2) };
	}

	if (token.startsWith('`')) {
		return { kind: 'code', text: token.slice(1, -1) };
	}

	if (token.startsWith('<@')) {
		return { kind: 'mention', text: mention(token, world) };
	}

	return { kind: 'emphasis', text: token.slice(1, -1) };
}

/**
 * Splits Discord's markdown subset into styled runs: bold, underline, code, italics and user mentions.
 * @param source The message text.
 * @param world The world, for the names mentions show.
 * @returns The runs in order.
 */
export function tokens(source: string | undefined, world: World | undefined): Token[] {
	const text = String(source ?? '');
	const found: Token[] = [];
	let last = 0;

	for (const match of text.matchAll(PATTERN)) {
		const index = match.index ?? 0;

		if (index > last) {
			found.push({ kind: 'text', text: text.slice(last, index) });
		}

		found.push(tokenOf(match[0], world));
		last = index + match[0].length;
	}

	if (last < text.length) {
		found.push({ kind: 'text', text: text.slice(last) });
	}

	return found;
}
