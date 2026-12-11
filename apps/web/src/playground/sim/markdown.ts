import { phoneZone } from '~/playground/discord-data/zones';
import { engine } from '~/playground/engine/engine';

import type { World } from './report';

export type MentionKind = 'user' | 'channel' | 'role' | 'everyone' | 'here';

export type Run = {
	text: string;
	bold?: boolean;
	italic?: boolean;
	underline?: boolean;
	strike?: boolean;
	spoiler?: boolean;
	code?: boolean;
	url?: string;
	mention?: { kind: MentionKind; id?: string };
	emoji?: { name: string; id: string; animated: boolean };
	timestamp?: { unix: number; format: string };
};

export type BlockKind =
	| 'paragraph'
	| 'heading'
	| 'subtext'
	| 'quote'
	| 'bullet'
	| 'ordered'
	| 'code_block';

export type Block = {
	kind: BlockKind;
	level?: number;
	number?: number;
	language?: string;
	runs: Run[];
};

const TIMESTAMP_OPTIONS: Record<string, Intl.DateTimeFormatOptions> = {
	t: { timeStyle: 'short' },
	T: { timeStyle: 'medium' },
	d: { dateStyle: 'short' },
	D: { dateStyle: 'long' },
	f: { dateStyle: 'long', timeStyle: 'short' },
	F: { dateStyle: 'full', timeStyle: 'short' },
};

/**
 * Parses Discord markdown with astral's Rust parser, the one core uses.
 * @param source The message text.
 * @returns The blocks in order.
 */
export function blocks(source: string | undefined): Block[] {
	return engine.tool<Block[]>('markdown', String(source ?? ''));
}

/**
 * The text a mention shows, named from the world where it can be.
 * @param run The mention run.
 * @param world The world, for user and channel names.
 * @returns The label.
 */
export function mentionLabel(run: Run, world: World | undefined): string {
	const mention = run.mention;

	switch (mention?.kind) {
		case 'user': {
			const user = world?.users?.[mention.id ?? ''];

			return `@${user?.global_name ?? user?.username ?? 'unknown'}`;
		}
		case 'channel':
			return `#${world && world.channel.id === mention.id ? world.channel.name : 'channel'}`;
		case 'role':
			return '@role';
		case 'everyone':
			return '@everyone';
		case 'here':
			return '@here';
		default:
			return run.text;
	}
}

/**
 * A timestamp written the way Discord's format letter asks.
 * @param unix Seconds since the epoch.
 * @param format One of t, T, d, D, f, F or R.
 * @returns The formatted time.
 */
export function timestampLabel(unix: number, format: string): string {
	const date = new Date(unix * 1000);

	if (format !== 'R') {
		return new Intl.DateTimeFormat(undefined, {
			...(TIMESTAMP_OPTIONS[format] ?? TIMESTAMP_OPTIONS.f),
			timeZone: phoneZone(),
		}).format(date);
	}

	const seconds = Math.round((date.getTime() - Date.now()) / 1000);
	const units: [Intl.RelativeTimeFormatUnit, number][] = [
		['year', 31_536_000],
		['month', 2_592_000],
		['day', 86_400],
		['hour', 3600],
		['minute', 60],
		['second', 1],
	];
	const [unit, size] = units.find(([, length]) => Math.abs(seconds) >= length) ?? ['second', 1];

	return new Intl.RelativeTimeFormat(undefined, { numeric: 'auto' }).format(
		Math.round(seconds / size),
		unit,
	);
}
