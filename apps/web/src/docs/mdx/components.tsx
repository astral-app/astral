import { Link } from '@tanstack/solid-router';
import { engineDownload } from 'virtual:astral-docs/engine';
// What MDX pages are written with. Tags not listed here compile to plain HTML (see `build/docs/mdx.ts`).
import type { JSX } from '@solidjs/web';
import { Show, omit } from 'solid-js';

import {
	AlertIcon,
	ChevronRightIcon,
	FileIcon,
	FolderIcon,
	InfoIcon,
	SparkleIcon,
} from '~/ui/icons';
import { CopyButton, StudioButton } from '~/docs/blocks';
import { pluginCount } from '~/site/data';
import { DocIcon } from '~/docs/icon';

import { Tab, Tabs } from './tabs';

const languages: Record<string, string> = {
	lua: 'Lua',
	luals: 'Lua',
	toml: 'TOML',
	sh: 'Shell',
	bash: 'Shell',
	json: 'JSON',
	text: 'Text',
	ts: 'TypeScript',
};

const MEGABYTE = 1_000_000;
const LUA_LANGUAGES = new Set(['lua', 'luals', 'pluto']);

type Tone = 'info' | 'tip' | 'warn';
type Route = { to: '/'; hash: string | undefined };
type PreProps = JSX.HTMLAttributes<HTMLPreElement> & {
	'data-title'?: string;
	'data-language'?: string;
};
type ChildrenProps = { children: JSX.Element };
type StepProps = { title: string; children?: JSX.Element };
type ToneProps = { title?: string; children: JSX.Element };
type CalloutProps = ToneProps & { type?: Tone };
type CardProps = { title: string; href: string; icon?: string; children?: JSX.Element };
type AccordionProps = { title: string; children: JSX.Element };
type FolderProps = { name: string; defaultOpen?: boolean; children?: JSX.Element };
type FileProps = { name: string; children?: JSX.Element };

/** Splits `/docs/sdk/ui#astral-sheet` into a route and a hash. */
function route(href: string): Route {
	const [to, hash] = href.split('#');

	return { to: to as '/', hash: hash || undefined };
}

function A(props: JSX.AnchorHTMLAttributes<HTMLAnchorElement>) {
	const rest = omit(props, 'href', 'children');
	const href = () => (typeof props.href === 'string' ? props.href : '');

	return (
		<Show
			when={href().startsWith('/') && !/\.\w+$/.test(href().split('#')[0])}
			fallback={
				<a
					{...rest}
					href={href()}
					{...(/^https?:/.test(href()) ? { target: '_blank', rel: 'noreferrer' } : {})}
				>
					{props.children}
				</a>
			}
		>
			<Link
				{...route(href())}
				class={typeof props.class === 'string' ? props.class : undefined}
			>
				{props.children}
			</Link>
		</Show>
	);
}

/** A Shiki block with its title (or language) and a copy button. */
function Pre(props: PreProps) {
	let pre: HTMLPreElement | undefined;
	const rest = omit(props, 'children', 'data-title', 'data-language');
	const label = () =>
		props['data-title'] ??
		languages[props['data-language'] ?? ''] ??
		props['data-language'] ??
		'Code';
	const isLua = () => LUA_LANGUAGES.has(props['data-language'] ?? '');

	return (
		<figure class='code-block'>
			<figcaption>
				<span>{label()}</span>
				<span class='code-actions'>
					<Show when={isLua()}>
						<StudioButton text={() => pre?.textContent ?? ''} title={label()} />
					</Show>
					<CopyButton text={() => pre?.textContent ?? ''} />
				</span>
			</figcaption>
			<pre {...rest} ref={(element) => (pre = element)}>
				{props.children}
			</pre>
		</figure>
	);
}

function Steps(props: ChildrenProps) {
	return <ol class='doc-steps'>{props.children}</ol>;
}

function Step(props: StepProps) {
	return (
		<li class='doc-step'>
			<p class='doc-step-title'>{props.title}</p>
			<Show when={props.children}>
				<div class='doc-step-body'>{props.children}</div>
			</Show>
		</li>
	);
}

const toneIcon = { info: InfoIcon, tip: SparkleIcon, warn: AlertIcon };

function Callout(props: CalloutProps) {
	const tone = () => props.type ?? 'info';
	const Icon = toneIcon[tone()];

	return (
		<aside class='doc-callout' data-tone={tone()}>
			<Icon />
			<div>
				<Show when={props.title}>
					<p class='doc-callout-title'>{props.title}</p>
				</Show>
				{props.children}
			</div>
		</aside>
	);
}

const tone = (type: Tone) => (props: ToneProps) => <Callout type={type} {...props} />;

function Cards(props: ChildrenProps) {
	return <div class='doc-cards'>{props.children}</div>;
}

function Card(props: CardProps) {
	const body = () => (
		<>
			<Show when={props.icon}>
				<span class='doc-card-icon'>
					<DocIcon name={props.icon} />
				</span>
			</Show>
			<span class='doc-card-title'>
				{props.title}
				<ChevronRightIcon />
			</span>
			<span class='doc-card-body'>{props.children}</span>
		</>
	);

	return (
		<Show
			when={props.href.startsWith('/')}
			fallback={
				<a class='doc-card' href={props.href}>
					{body()}
				</a>
			}
		>
			<Link {...route(props.href)} class='doc-card'>
				{body()}
			</Link>
		</Show>
	);
}

function Accordions(props: ChildrenProps) {
	return <div class='doc-accordions'>{props.children}</div>;
}

function Accordion(props: AccordionProps) {
	return (
		<details class='doc-accordion'>
			<summary>
				{props.title}
				<ChevronRightIcon />
			</summary>
			<div class='doc-accordion-body'>{props.children}</div>
		</details>
	);
}

function Files(props: ChildrenProps) {
	return <ul class='doc-files'>{props.children}</ul>;
}

function Folder(props: FolderProps) {
	return (
		<li>
			<details open={props.defaultOpen ?? true}>
				<summary>
					<FolderIcon />
					{props.name}
				</summary>
				<ul>{props.children}</ul>
			</details>
		</li>
	);
}

function File(props: FileProps) {
	return (
		<li class='doc-file'>
			<FileIcon />
			<span>{props.name}</span>
			<Show when={props.children}>
				<span class='doc-file-note'>{props.children}</span>
			</Show>
		</li>
	);
}

/** How many plugins the marketplace lists, counted from the catalog at build time. */
const PluginCount = () => <>{pluginCount}</>;
const EngineDownload = () => (
	<>{engineDownload ? `${(engineDownload / MEGABYTE).toFixed(1)} MB` : 'the whole engine'}</>
);

export const components = {
	a: A,
	pre: Pre,
	Steps,
	Step,
	Callout,
	Note: tone('info'),
	Tip: tone('tip'),
	Warning: tone('warn'),
	Tabs,
	Tab,
	Cards,
	Card,
	Accordions,
	Accordion,
	Files,
	Folder,
	File,
	Icon: DocIcon,
	PluginCount,
	EngineDownload,
};
