import { For, Show, createEffect } from 'solid-js';

import type { TextPart } from '~/studio/engine/rust/lint-flow-text.gen';

import type { ScopeValue } from './engine';
import { samePhrase, tidied, withValue, type Caret } from './phrase';

export type PhraseInputProps = {
	label: string;
	parts: TextPart[];
	values: ScopeValue[];
	onChange: (parts: TextPart[]) => void;
};

function partOf(node: Node): TextPart {
	const code = node instanceof HTMLElement ? node.dataset.code : undefined;

	return code === undefined
		? { part: 'text', text: node.nodeName === 'BR' ? '\n' : (node.textContent ?? '') }
		: { part: 'value', code };
}

function caretIn(box: HTMLElement): Caret | undefined {
	const { anchorNode, anchorOffset = 0 } = getSelection() ?? {};

	if (anchorNode === box) {
		return { part: anchorOffset, offset: 0 };
	}

	const part = [...box.childNodes].findIndex((node) => node === anchorNode);

	return part < 0 ? undefined : { part, offset: anchorOffset };
}

/**
 * A text box that shows the values put into a text as chips, so typed brackets stay brackets.
 * @param props The box's label, the text's parts, the values in scope, and what to do with an edit.
 * @returns The box, with a list of values to insert.
 */
export function PhraseInput(props: PhraseInputProps) {
	let box: HTMLDivElement | undefined;
	let caret: Caret | undefined;

	const written = () => tidied([...(box?.childNodes ?? [])].map(partOf));

	function chip(code: string): HTMLElement {
		const element = document.createElement('span');

		element.className = 'flow-chip';
		element.contentEditable = 'false';
		element.dataset.code = code;
		element.title = code;
		element.textContent = props.values.find((value) => value.code === code)?.label ?? code;

		return element;
	}

	function show(parts: TextPart[]) {
		box?.replaceChildren(
			...parts.map((part) => (part.part === 'text' ? part.text : chip(part.code))),
		);
	}

	function commit(parts: TextPart[]) {
		if (!samePhrase(parts, props.parts)) {
			props.onChange(parts);
		}
	}

	function insertValue(event: Event & { currentTarget: HTMLSelectElement }) {
		const code = event.currentTarget.value;

		event.currentTarget.value = '';
		commit(withValue(written(), caret, code));
	}

	function finishOnEnter(event: KeyboardEvent) {
		if (event.key === 'Enter' && !event.shiftKey && !event.isComposing) {
			event.preventDefault();
			box?.blur();
		}
	}

	createEffect(() => props.parts, show);

	return (
		<div class='flow-inline'>
			<div
				ref={(element) => (box = element)}
				class='flow-phrase'
				contenteditable='plaintext-only'
				role='textbox'
				aria-label={props.label}
				spellcheck={false}
				onKeyDown={finishOnEnter}
				onBlur={() => {
					caret = box && caretIn(box);
					commit(written());
				}}
			/>
			<Show when={props.values.length > 0}>
				<select
					class='flow-insert'
					aria-label='Insert a value'
					value=''
					onChange={insertValue}
				>
					<option value='' disabled>
						+ value
					</option>
					<For each={props.values} keyed={(value) => value.code}>
						{(value) => <option value={value().code}>{value().label}</option>}
					</For>
				</select>
			</Show>
		</div>
	);
}
