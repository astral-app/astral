import type { JSX } from '@solidjs/web';
import { For, Show } from 'solid-js';

import { css, hue, initials, list, type DecorationSpec, type User, type World } from './report';
import { tokens, type Token } from './markdown';
import { Icon } from './icon';

type AvatarProps = { user?: User; size?: number; extra?: string; children?: JSX.Element };
type NavBarProps = {
	title?: string;
	back?: () => void;
	trailing?: JSX.Element;
	children?: JSX.Element;
};
type PillProps = { spec: DecorationSpec };
type DecoratedProps = { specs?: DecorationSpec[]; children: JSX.Element };
type MarkdownProps = {
	text?: string;
	world?: World;
	extra?: string;
	color?: string;
	align?: string;
};

/**
 * A round avatar in the user's hue with their initial.
 * @param props The user, size in pixels, extra class and an overlay such as a presence dot.
 * @returns The avatar.
 */
export function Avatar(props: AvatarProps) {
	const size = () => props.size ?? 40;

	return (
		<div
			class={['avatar', props.extra]}
			style={{
				width: `${size()}px`,
				height: `${size()}px`,
				'font-size': `${Math.round(size() * 0.42)}px`,
				background: `hsl(${hue(props.user?.id ?? '')}, 55%, 52%)`,
			}}
		>
			{initials(props.user?.global_name || props.user?.username)}
			{props.children}
		</div>
	);
}

/**
 * The top bar of a screen: a back chevron, the title and an optional trailing action.
 * @param props The title or title content, the back handler and the trailing action.
 * @returns The bar.
 */
export function NavBar(props: NavBarProps) {
	return (
		<div class='nav-bar'>
			<button class='nav-back' type='button' onClick={() => props.back?.()}>
				{props.back ? '‹' : ''}
			</button>
			<div class='nav-title'>{props.children ?? props.title}</div>
			{props.trailing ?? <div class='nav-spacer' />}
		</div>
	);
}

function Pill(props: PillProps) {
	const shape = () => props.spec.shape ?? 'pill';
	const colors = () => list(props.spec.colors).map((color) => css(color));

	function background(): string | undefined {
		if (shape() === 'text') {
			return undefined;
		}

		return colors().length > 1
			? `linear-gradient(90deg, ${colors().join(', ')})`
			: css(colors()[0] ?? props.spec.color, 'var(--blurple)');
	}

	function color(): string {
		return shape() === 'text'
			? css(props.spec.text_color ?? props.spec.color, 'var(--blurple)')
			: css(props.spec.text_color, '#fff');
	}

	return (
		<span
			class={['deco', `deco-${shape()}`, { sheen: props.spec.sheen }]}
			style={{ background: background(), color: color() }}
		>
			<Show when={props.spec.icon}>
				<Icon
					name={props.spec.icon}
					size={12}
					color={props.spec.tint ?? props.spec.text_color}
				/>
			</Show>
			{props.spec.text ?? ''}
		</span>
	);
}

/**
 * Wraps a name with the decorations plugins attach to it, leading ones before and trailing ones after.
 * @param props The decorations and the name.
 * @returns The decorated name.
 */
export function Decorated(props: DecoratedProps) {
	const leading = () => list(props.specs).filter((spec) => !spec.trailing);
	const trailing = () => list(props.specs).filter((spec) => spec.trailing);

	return (
		<span class='decorated'>
			<For each={leading()}>{(spec) => <Pill spec={spec} />}</For>
			{props.children}
			<For each={trailing()}>{(spec) => <Pill spec={spec} />}</For>
		</span>
	);
}

function run(token: Token): JSX.Element {
	switch (token.kind) {
		case 'strong':
			return <strong>{token.text}</strong>;
		case 'underline':
			return <u>{token.text}</u>;
		case 'code':
			return <code>{token.text}</code>;
		case 'mention':
			return <span class='mention'>{token.text}</span>;
		case 'emphasis':
			return <em>{token.text}</em>;
		default:
			return token.text;
	}
}

/**
 * Message text with Discord's markdown subset drawn.
 * @param props The text, the world for mentions, an extra class, a named colour and the alignment.
 * @returns The text block.
 */
export function Markdown(props: MarkdownProps) {
	return (
		<div
			class={['content', props.extra]}
			data-color={props.color}
			style={{ 'text-align': props.align as JSX.CSSProperties['text-align'] }}
		>
			<For each={tokens(props.text, props.world)}>{(token) => run(token)}</For>
		</div>
	);
}
