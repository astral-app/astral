import './phone-keyboard.css';

import { For, Show, createMemo, createSignal } from 'solid-js';

import type { Field } from '~/studio/sim/field';
import type { PhonePlatform } from '~/studio/session';

import {
	EMOJI,
	type Edited,
	type Key,
	type KeyboardLayer,
	autocorrect,
	deleteBack,
	keyRows,
	keyboardHeight,
	pickSuggestion,
	startsSentence,
	suggestionBarHeight,
	suggestions,
	typeText,
} from './keyboard-layout';

const FINISHES_WORD = /^[\s.,!?;:]$/;

/**
 * The platform's on-screen keyboard over the bottom of the simulated phone, typing into the focused composer.
 * @param props The platform and the field it types into.
 * @returns The keyboard.
 */
export function PhoneKeyboard(props: { platform: PhonePlatform; field: Field }) {
	const [layer, setLayer] = createSignal<KeyboardLayer>('letters');
	const [shiftLocked, setShiftLocked] = createSignal(false);
	const [shiftOnce, setShiftOnce] = createSignal(false);
	const [before, setBefore] = createSignal(textBefore());
	const shifted = () => shiftLocked() || shiftOnce() || startsSentence(before());
	const rows = createMemo(() => keyRows(props.platform, layer()));
	const offered = createMemo(() => suggestions(before()));

	function textBefore(): string {
		return props.field.value.slice(0, props.field.selectionStart ?? props.field.value.length);
	}

	function apply({ value, caret }: Edited) {
		props.field.value = value;
		props.field.setSelectionRange(caret, caret);
		props.field.dispatchEvent(
			new InputEvent('input', { bubbles: true, inputType: 'insertText' }),
		);
		setBefore(textBefore());
	}

	function selection(): [string, number, number] {
		const { value } = props.field;

		return [
			value,
			props.field.selectionStart ?? value.length,
			props.field.selectionEnd ?? value.length,
		];
	}

	function typeChar(text: string) {
		const [value, start, end] = selection();
		const fixed =
			FINISHES_WORD.test(text) && start === end
				? autocorrect(value, start)
				: { value, caret: start };
		const grown = fixed.caret - start;

		apply(typeText(fixed.value, fixed.caret, end + grown, text));
		setShiftOnce(false);
	}

	function press(key: Key) {
		const [value, start, end] = selection();

		switch (key.kind) {
			case 'char':
				typeChar(shifted() && layer() === 'letters' ? key.value.toUpperCase() : key.value);
				break;
			case 'space':
				typeChar(' ');
				break;
			case 'delete':
				apply(deleteBack(value, start, end));
				break;
			case 'shift':
				if (shiftOnce()) {
					setShiftLocked(true);
					setShiftOnce(false);
				} else {
					setShiftLocked(false);
					setShiftOnce(!shifted());
				}
				break;
			case 'layer':
				setLayer(key.value as KeyboardLayer);
				break;
			case 'return':
				apply(autocorrect(value, start));
				props.field.dispatchEvent(
					new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }),
				);
				setBefore(textBefore());
		}
	}

	function pick(word: string) {
		const [value, start] = selection();

		apply(pickSuggestion(value, start, word));
	}

	function hold(event: PointerEvent) {
		event.preventDefault();
		event.stopPropagation();
	}

	return (
		<div
			class={['phone-keyboard', `phone-keyboard-${props.platform}`]}
			style={{ height: `${keyboardHeight(props.platform)}px` }}
			onPointerDown={hold}
			onPointerUp={(event) => event.stopPropagation()}
			onPointerMove={(event) => event.stopPropagation()}
			role='group'
			aria-label='Simulated keyboard'
		>
			<div
				class='phone-keyboard-suggestions'
				style={{ height: `${suggestionBarHeight()}px` }}
			>
				<For each={offered()}>
					{(suggestion) => (
						<button
							type='button'
							class={['phone-keyboard-suggestion', { best: suggestion.best }]}
							onClick={() => pick(suggestion.word)}
						>
							{suggestion.label}
						</button>
					)}
				</For>
			</div>
			<Show when={layer() === 'emoji'}>
				<div class='phone-keyboard-emoji'>
					<For each={EMOJI}>
						{(emoji) => (
							<button
								type='button'
								class='phone-keyboard-emoji-key'
								onClick={() => typeChar(emoji)}
							>
								{emoji}
							</button>
						)}
					</For>
				</div>
			</Show>
			<div class='phone-keyboard-keys'>
				<For each={rows()}>
					{(row) => (
						<div class='phone-keyboard-row'>
							<For each={row}>
								{(key) => (
									<button
										type='button'
										class={[
											'phone-keyboard-key',
											`key-${key.kind}`,
											{
												active: key.kind === 'shift' && shifted(),
												locked: key.kind === 'shift' && shiftLocked(),
											},
										]}
										style={{ flex: String(key.width) }}
										aria-label={key.kind === 'char' ? key.value : key.kind}
										onClick={() => press(key)}
									>
										{key.kind === 'char' && shifted() && layer() === 'letters'
											? key.label.toUpperCase()
											: key.label}
									</button>
								)}
							</For>
						</div>
					)}
				</For>
			</div>
		</div>
	);
}
