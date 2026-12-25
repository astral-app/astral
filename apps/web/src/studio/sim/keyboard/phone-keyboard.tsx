import './phone-keyboard.css';

import { For, Show, createMemo, createSignal } from 'solid-js';

import type { Field } from '~/studio/sim/field';
import type { PhonePlatform } from '~/studio/session';

import type { Key, Layers, Pressing } from '~/studio/engine/rust/studio-keyboard.gen';
import { keyboardHints, keyboardOf, pressKey } from '~/studio/engine/tools';

/**
 * The platform's on-screen keyboard over the bottom of the simulated phone, typing into the focused composer.
 * @param props The platform and the field it types into.
 * @returns The keyboard.
 */
export function PhoneKeyboard(props: { platform: PhonePlatform; field: Field }) {
	const [layer, setLayer] = createSignal<keyof Layers>('letters');
	const [shiftLocked, setShiftLocked] = createSignal(false);
	const [shiftOnce, setShiftOnce] = createSignal(false);
	const [before, setBefore] = createSignal(textBefore());
	const hints = createMemo(() => keyboardHints(before()));
	const shifted = () => shiftLocked() || shiftOnce() || hints().starts_sentence;
	const keyboard = createMemo(() => keyboardOf(props.platform));

	function textBefore(): string {
		return props.field.value.slice(0, props.field.selectionStart ?? props.field.value.length);
	}

	function apply(does: Pressing, text = '') {
		const { value, selectionStart, selectionEnd } = props.field;
		const edited = pressKey({
			does,
			text,
			value,
			start: selectionStart ?? value.length,
			end: selectionEnd ?? value.length,
		});

		props.field.value = edited.value;
		props.field.setSelectionRange(edited.caret, edited.caret);
		props.field.dispatchEvent(
			new InputEvent('input', { bubbles: true, inputType: 'insertText' }),
		);
		setBefore(textBefore());
	}

	function typeChar(text: string) {
		apply('type', text);
		setShiftOnce(false);
	}

	function press(key: Key) {
		switch (key.kind) {
			case 'char':
				typeChar(shifted() && layer() === 'letters' ? key.value.toUpperCase() : key.value);
				break;
			case 'space':
				typeChar(' ');
				break;
			case 'delete':
				apply('delete');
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
				setLayer(key.value as keyof Layers);
				break;
			case 'return':
				apply('finish');
				props.field.dispatchEvent(
					new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }),
				);
				setBefore(textBefore());
		}
	}

	function hold(event: PointerEvent) {
		event.preventDefault();
		event.stopPropagation();
	}

	return (
		<div
			class={['phone-keyboard', `phone-keyboard-${props.platform}`]}
			style={{ height: `${keyboard().height}px` }}
			onPointerDown={hold}
			onPointerUp={(event) => event.stopPropagation()}
			onPointerMove={(event) => event.stopPropagation()}
			role='group'
			aria-label='Simulated keyboard'
		>
			<div
				class='phone-keyboard-suggestions'
				style={{ height: `${keyboard().suggestion_bar}px` }}
			>
				<For each={hints().suggestions}>
					{(suggestion) => (
						<button
							type='button'
							class={['phone-keyboard-suggestion', { best: suggestion.best }]}
							onClick={() => apply('pick', suggestion.word)}
						>
							{suggestion.label}
						</button>
					)}
				</For>
			</div>
			<Show when={layer() === 'emoji'}>
				<div class='phone-keyboard-emoji'>
					<For each={keyboard().emoji}>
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
				<For each={keyboard().layers[layer()]}>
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
