<script lang="ts">
	import { indentAfter, indentOf, type ApiEntry, type Problem } from "../engine/tools.ts";
	import { candidates, highlight, prefixAt, type Candidate } from "./language.ts";

	type Props = {
		value: string;
		entries: Map<string, ApiEntry>;
		problems: Problem[];
		oninput?: (value: string) => void;
		onrun?: () => void;
		onformat?: () => void;
	};

	let { value = $bindable(), entries, problems, oninput, onrun, onformat }: Props = $props();

	const DEDENTING = /^\s*(?:end|else|elseif|until|[)\]}])$/;
	const MOVES: Record<string, number> = { ArrowDown: 1, ArrowUp: -1 };

	let textarea = $state<HTMLTextAreaElement>();
	let scrollTop = $state(0);
	let scrollLeft = $state(0);
	let lineHeight = $state(20);
	let paddingTop = $state(0);
	let popup = $state<{ items: Candidate[]; selected: number; prefix: string; x: number; y: number } | null>(null);

	const html = $derived(highlight(value));
	const lineCount = $derived(value.split("\n").length);
	const byLine = $derived.by(() => {
		const map = new Map<number, Problem>();
		for (const problem of problems) if (!map.has(problem.line)) map.set(problem.line, problem);
		return map;
	});

	$effect(() => {
		if (!textarea) return;
		const style = getComputedStyle(textarea);
		lineHeight = parseFloat(style.lineHeight);
		paddingTop = parseFloat(style.paddingTop);
	});

	function changed() {
		if (!textarea) return;
		value = textarea.value;
		oninput?.(value);
	}

	function lineStart(caret: number) {
		return value.lastIndexOf("\n", caret - 1) + 1;
	}

	function characterWidth(area: HTMLTextAreaElement) {
		const context = document.createElement("canvas").getContext("2d");
		if (!context) return 8;
		const style = getComputedStyle(area);
		context.font = `${style.fontSize} ${style.fontFamily}`;
		return context.measureText("M").width;
	}

	function caretPoint(area: HTMLTextAreaElement, caret: number) {
		const before = area.value.slice(0, caret);
		const line = before.split("\n").length - 1;
		const column = before.slice(before.lastIndexOf("\n") + 1).replace(/\t/g, "    ").length;
		const style = getComputedStyle(area);
		return {
			x: parseFloat(style.paddingLeft) + column * characterWidth(area) - area.scrollLeft,
			y: parseFloat(style.paddingTop) + (line + 1) * parseFloat(style.lineHeight) - area.scrollTop,
		};
	}

	function newline(area: HTMLTextAreaElement) {
		const caret = area.selectionStart;
		area.setRangeText(`\n${indentAfter(area.value.slice(0, caret))}`, caret, area.selectionEnd, "end");
		changed();
	}

	function dedent(area: HTMLTextAreaElement) {
		const caret = area.selectionStart;
		const start = lineStart(caret);
		const end = area.value.indexOf("\n", caret);
		const line = area.value.slice(start, end < 0 ? undefined : end);
		if (!DEDENTING.test(line)) return;
		const indent = indentOf(area.value.slice(0, Math.max(0, start - 1)), line.trim());
		const current = /^\s*/.exec(line)?.[0] ?? "";
		if (current === indent) return;
		area.setRangeText(indent, start, start + current.length, "end");
		area.selectionStart = area.selectionEnd = caret - current.length + indent.length;
		changed();
	}

	function open(area: HTMLTextAreaElement, forced: boolean) {
		const caret = area.selectionStart;
		const prefix = prefixAt(area.value, caret);
		if (!forced && (prefix.length < 2 || !/[.\w]$/.test(prefix))) return close();
		const items = candidates(entries, prefix);
		if (items.length === 0) return close();
		const point = caretPoint(area, caret);
		popup = { items, selected: 0, prefix, x: Math.max(0, point.x), y: point.y + 4 };
	}

	function close() {
		popup = null;
	}

	function accept() {
		if (!textarea || !popup) return;
		const item = popup.items[popup.selected];
		if (!item) return close();
		const partial = popup.prefix.slice(popup.prefix.lastIndexOf(".") + 1);
		const caret = textarea.selectionStart;
		textarea.setRangeText(item.kind === "function" ? `${item.name}(` : item.name, caret - partial.length, caret, "end");
		close();
		changed();
	}

	function keydown(event: KeyboardEvent & { currentTarget: HTMLTextAreaElement }) {
		const area = event.currentTarget;
		const command = event.metaKey || event.ctrlKey;
		if (event.key === " " && event.ctrlKey) {
			event.preventDefault();
			open(area, true);
			return;
		}
		if (popup) {
			if (event.key in MOVES) popup.selected = (popup.selected + MOVES[event.key] + popup.items.length) % popup.items.length;
			else if (event.key === "Enter" || event.key === "Tab") accept();
			else if (event.key === "Escape") close();
			else return;
			event.preventDefault();
			return;
		}
		if (event.key === "Tab") {
			event.preventDefault();
			area.setRangeText("\t", area.selectionStart, area.selectionEnd, "end");
			changed();
		} else if (event.key === "Enter" && command) {
			event.preventDefault();
			onrun?.();
		} else if (event.key.toLowerCase() === "s" && command) {
			event.preventDefault();
			onformat?.();
		} else if (event.key === "Enter" && !event.shiftKey && !event.altKey && !event.isComposing) {
			event.preventDefault();
			newline(area);
		}
	}

	function input(event: Event & { currentTarget: HTMLTextAreaElement }) {
		const area = event.currentTarget;
		changed();
		const kind = event instanceof InputEvent ? event.inputType : "";
		if (kind === "insertText") dedent(area);
		if (kind.startsWith("insert")) open(area, false);
		else close();
	}

	function scrolled(event: Event & { currentTarget: HTMLTextAreaElement }) {
		scrollTop = event.currentTarget.scrollTop;
		scrollLeft = event.currentTarget.scrollLeft;
		close();
	}

	export function replace(text: string) {
		if (!textarea || text === value) return;
		const caret = textarea.selectionStart;
		const line = value.slice(0, caret).split("\n").length - 1;
		const column = caret - lineStart(caret);
		const scroll = textarea.scrollTop;
		textarea.focus();
		textarea.select();
		if (!document.execCommand("insertText", false, text)) textarea.value = text;
		const lines = text.split("\n");
		const offset = lines.slice(0, line).reduce((total, current) => total + current.length + 1, 0);
		textarea.selectionStart = textarea.selectionEnd = offset + Math.min(column, (lines[line] ?? "").length);
		textarea.scrollTop = scroll;
		changed();
	}

	export function reveal(line: number) {
		if (!textarea) return;
		const lines = value.split("\n");
		const offset = lines.slice(0, line - 1).reduce((total, current) => total + current.length + 1, 0);
		textarea.focus();
		textarea.selectionStart = textarea.selectionEnd = offset + (/^\s*/.exec(lines[line - 1] ?? "")?.[0].length ?? 0);
		textarea.scrollTop = Math.max(0, (line - 4) * lineHeight);
	}
</script>

<div class="code-editor">
	<div class="code-gutter">
		<div class="code-numbers" style:transform="translateY({-scrollTop}px)">
			{#each { length: lineCount } as _, index (index)}
				{@const problem = byLine.get(index + 1)}
				<div class="line-number {problem ? `has-${problem.severity}` : ''}" title={problem?.message}>{index + 1}</div>
			{/each}
		</div>
	</div>
	<div class="code-marks" style:transform="translateY({-scrollTop}px)">
		{#each [...byLine.values()].filter((problem) => problem.severity !== "info") as problem (problem.line)}
			<div class="code-mark mark-{problem.severity}" style:top="{paddingTop + (problem.line - 1) * lineHeight}px" style:height="{lineHeight}px"></div>
		{/each}
	</div>
	<pre class="code-highlight" aria-hidden="true" {@attach (node) => {
		node.scrollTop = scrollTop;
		node.scrollLeft = scrollLeft;
	}}><code>{@html html}</code></pre>
	<textarea
		bind:this={textarea}
		{value}
		spellcheck="false"
		wrap="off"
		aria-label="Plugin source"
		onkeydown={keydown}
		oninput={input}
		onscroll={scrolled}
		onblur={() => setTimeout(close, 100)}
		onclick={close}
	></textarea>
	{#if popup}
		<ul class="completions" style:left="{popup.x}px" style:top="{popup.y}px">
			{#each popup.items as item, index (item.path)}
				<li
					class:selected={index === popup.selected}
					title={item.doc || undefined}
					onmousedown={(event) => {
						event.preventDefault();
						if (popup) popup.selected = index;
						accept();
					}}
					role="option"
					aria-selected={index === popup.selected}
				>
					<span class="completion-kind kind-{item.kind}">{item.kind[0]}</span><span class="completion-name">{item.name}</span><span class="completion-detail">{item.detail}</span>
				</li>
			{/each}
			{#if popup.items[popup.selected]?.doc}<li class="completion-doc">{popup.items[popup.selected].doc}</li>{/if}
		</ul>
	{/if}
</div>
