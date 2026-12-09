// The building blocks docs pages are written with.
import type { JSX } from "@solidjs/web";
import { Link } from "@tanstack/solid-router";
import { For, Show, createSignal } from "solid-js";
import type { docLink } from "~/site/doc-link";
import { AlertIcon, CheckIcon, ChevronRightIcon, CopyIcon, InfoIcon } from "~/ui/icons";
import { toast } from "~/ui";

export function H2(props: { id: string; children: JSX.Element }) {
	return (
		<h2 id={props.id} class="doc-h2">
			<a href={`#${props.id}`}>{props.children}</a>
		</h2>
	);
}

export function Steps(props: { label?: string; items: { title: string; note?: string }[] }) {
	return (
		<div class="doc-steps">
			<Show when={props.label}>
				<p class="doc-steps-label">{props.label}</p>
			</Show>
			<ol>
				<For each={props.items}>
					{(item, index) => (
						<li>
							<span class="doc-step-n">{index() + 1}</span>
							<span class="doc-step-title">{item.title}</span>
							<Show when={item.note}>
								<span class="doc-step-note">{item.note}</span>
							</Show>
						</li>
					)}
				</For>
			</ol>
		</div>
	);
}

export function DataTable(props: { head: [string, string]; rows: [JSX.Element, JSX.Element][] }) {
	return (
		<div class="doc-table">
			<table>
				<thead>
					<tr>
						<th>{props.head[0]}</th>
						<th>{props.head[1]}</th>
					</tr>
				</thead>
				<tbody>
					<For each={props.rows}>
						{(row) => (
							<tr>
								<th scope="row">{row[0]}</th>
								<td>{row[1]}</td>
							</tr>
						)}
					</For>
				</tbody>
			</table>
		</div>
	);
}

export function Callout(props: { tone?: "tip" | "warn"; children: JSX.Element }) {
	return (
		<aside class="doc-callout" data-tone={props.tone ?? "tip"}>
			{props.tone === "warn" ? <AlertIcon /> : <InfoIcon />}
			<div>{props.children}</div>
		</aside>
	);
}

export type CardLink = { link: { to: "/design" } | ReturnType<typeof docLink>; title: string; body: string; icon: () => JSX.Element };

export function LinkCards(props: { cards: CardLink[] }) {
	return (
		<div class="doc-cards">
			<For each={props.cards}>
				{(card) => (
					<Link {...card.link} class="doc-card">
						<span class="doc-card-icon">{card.icon()}</span>
						<span class="doc-card-title">
							{card.title}
							<ChevronRightIcon />
						</span>
						<span class="doc-card-body">{card.body}</span>
					</Link>
				)}
			</For>
		</div>
	);
}

export function Code(props: { children: JSX.Element }) {
	return <code class="doc-code">{props.children}</code>;
}

// A small Lua/Pluto highlighter: enough colour to read by, no dependency.
const tokenPattern =
	/(--[^\n]*)|("(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*')|\b(local|fn|function|end|return|if|then|else|elseif|for|in|do|while|not|and|or|nil|true|false)\b|(\b\d+(?:\.\d+)?\b)|([A-Za-z_][\w]*)(?=\s*\()/g;
const tokenClass = ["tk-comment", "tk-str", "tk-kw", "tk-num", "tk-fn"];

function highlight(code: string) {
	const parts: { text: string; cls?: string }[] = [];
	let last = 0;
	for (const match of code.matchAll(tokenPattern)) {
		if (match.index > last) parts.push({ text: code.slice(last, match.index) });
		const group = match.slice(1).findIndex((value) => value !== undefined);
		parts.push({ text: match[0], cls: tokenClass[group] });
		last = match.index + match[0].length;
	}
	parts.push({ text: code.slice(last) });
	return parts;
}

export function CodeBlock(props: { code: string; title?: string }) {
	const [copied, setCopied] = createSignal(false);
	const copy = async () => {
		await navigator.clipboard.writeText(props.code);
		setCopied(true);
		toast.success("Copied to clipboard");
		setTimeout(() => setCopied(false), 1600);
	};
	return (
		<figure class="code-block">
			<figcaption>
				<span>{props.title ?? "Lua"}</span>
				<button type="button" class="code-copy" aria-label="Copy code" onClick={copy}>
					{copied() ? <CheckIcon /> : <CopyIcon />}
				</button>
			</figcaption>
			<pre>
				<code>
					<For each={highlight(props.code)}>{(part) => <span class={part.cls}>{part.text}</span>}</For>
				</code>
			</pre>
		</figure>
	);
}
