import type { World } from "./report.ts";

export type Token =
	| { kind: "text" | "strong" | "underline" | "code" | "emphasis"; text: string }
	| { kind: "mention"; text: string };

const PATTERN = /(\*\*[^*]+\*\*|`[^`]+`|<@!?\d+>|\*[^*]+\*|__[^_]+__)/g;

function mention(token: string, world: World | undefined): string {
	const user = world?.users?.[token.replace(/\D/g, "")];
	return `@${user?.global_name ?? user?.username ?? "unknown"}`;
}

export function tokens(source: string | undefined, world: World | undefined): Token[] {
	const text = String(source ?? "");
	const found: Token[] = [];
	let last = 0;
	for (const match of text.matchAll(PATTERN)) {
		const index = match.index ?? 0;
		if (index > last) found.push({ kind: "text", text: text.slice(last, index) });
		const token = match[0];
		if (token.startsWith("**")) found.push({ kind: "strong", text: token.slice(2, -2) });
		else if (token.startsWith("__")) found.push({ kind: "underline", text: token.slice(2, -2) });
		else if (token.startsWith("`")) found.push({ kind: "code", text: token.slice(1, -1) });
		else if (token.startsWith("<@")) found.push({ kind: "mention", text: mention(token, world) });
		else found.push({ kind: "emphasis", text: token.slice(1, -1) });
		last = index + token.length;
	}
	if (last < text.length) found.push({ kind: "text", text: text.slice(last) });
	return found;
}
