import { createStore, type NoFn } from 'solid-js';

import type { Theme } from '~/studio/theme';

import type { Bundle } from './bundle';
import type { EmojiPack } from './emoji-pack';
import type { FontPack } from './font-pack';
import type { IconPack } from './icon-pack';
import type { Shader } from './shader';
import type { SoundPack } from './sound-pack';

/** The addons the studio builds, each held in a store. */
export type Editable = Theme | IconPack | FontPack | EmojiPack | SoundPack | Shader | Bundle;

type Write = (change: (draft: Editable) => void) => void;

// Each store's writer, so builders can edit the store they're handed without a second prop.
const writers = new WeakMap<Editable, Write>();

/**
 * Wraps an addon in a store that `edit` can write to.
 * @param value The initial value.
 * @returns The store, read reactively like the plain object.
 */
export function editable<T extends Editable>(value: T): T {
	const [store, set] = createStore<T>(value as NoFn<T>);

	writers.set(store, (change) => {
		set((draft) => {
			change(draft);
		});
	});

	return store;
}

/**
 * Writes to a store made by `editable` through a draft.
 * @param store The store.
 * @param change Mutates the draft in place.
 */
export function edit<T extends Editable>(store: T, change: (draft: T) => void): void {
	const write = writers.get(store);

	if (!write) {
		throw new Error('edit() needs a store made by editable()');
	}

	write((draft) => {
		change(draft as T);
	});
}
