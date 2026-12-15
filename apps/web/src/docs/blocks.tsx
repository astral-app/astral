// Code blocks: the copy button docs pages share, and the highlighted Lua block the landing page shows.
import './blocks.css';

import { For, createSignal } from 'solid-js';

import { CheckIcon, CopyIcon, ExternalIcon } from '~/ui/icons';
import { sharedLink } from '~/playground/share';
import { toast } from '~/ui';

type CopyButtonProps = { text: () => string; label?: string };
type CodeBlockProps = { code: string; title?: string };
type StudioButtonProps = { text: () => string; title: string };

/**
 * Copies `text()` and confirms with a tick.
 * @param props The text to copy and the button's label.
 * @returns The button.
 */
export function CopyButton(props: CopyButtonProps) {
	const [copied, setCopied] = createSignal(false);

	async function copy(): Promise<void> {
		await navigator.clipboard.writeText(props.text());
		setCopied(true);
		toast.success('Copied to clipboard');
		setTimeout(() => setCopied(false), 1600);
	}

	return (
		<button
			type='button'
			class='code-copy'
			aria-label={props.label ?? 'Copy code'}
			onClick={copy}
		>
			{copied() ? <CheckIcon /> : <CopyIcon />}
		</button>
	);
}

/**
 * Opens a code sample as a plugin in the addon studio, in a new tab.
 * @param props The sample's text and the project title it opens under.
 * @returns The button.
 */
export function StudioButton(props: StudioButtonProps) {
	async function open(): Promise<void> {
		const link = await sharedLink({ title: props.title, source: props.text() }, '/studio');

		window.open(link, '_blank', 'noopener');
	}

	return (
		<button
			type='button'
			class='code-copy code-studio'
			aria-label='Open in addon studio'
			title='Open in addon studio'
			onClick={() => void open()}
		>
			<ExternalIcon />
		</button>
	);
}

// A small Lua/Pluto highlighter for code built at runtime; docs pages are highlighted by Shiki at build time.
const tokenPattern =
	/(--[^\n]*)|("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*')|\b(local|fn|function|end|return|if|then|else|elseif|for|in|do|while|not|and|or|nil|true|false)\b|(\b\d+(?:\.\d+)?\b)|([A-Za-z_][\w]*)(?=\s*\()/g;
const tokenClass = ['tk-comment', 'tk-str', 'tk-kw', 'tk-num', 'tk-fn'];

function highlight(code: string) {
	const parts: { text: string; cls?: string }[] = [];
	let last = 0;

	for (const match of code.matchAll(tokenPattern)) {
		if (match.index > last) {
			parts.push({ text: code.slice(last, match.index) });
		}

		const group = match.slice(1).findIndex((value) => value !== undefined);

		parts.push({ text: match[0], cls: tokenClass[group] });
		last = match.index + match[0].length;
	}

	parts.push({ text: code.slice(last) });

	return parts;
}

/**
 * A Lua block highlighted in the browser, for code the page builds itself.
 * @param props The code and its title.
 * @returns The block.
 */
export function CodeBlock(props: CodeBlockProps) {
	return (
		<figure class='code-block'>
			<figcaption>
				<span>{props.title ?? 'Lua'}</span>
				<span class='code-actions'>
					<StudioButton text={() => props.code} title={props.title ?? 'Lua'} />
					<CopyButton text={() => props.code} />
				</span>
			</figcaption>
			<pre>
				<code>
					<For each={highlight(props.code)}>
						{(part) => <span class={part.cls}>{part.text}</span>}
					</For>
				</code>
			</pre>
		</figure>
	);
}
