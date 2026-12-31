import { createStore, type NoFn } from 'solid-js';

import type { Theme } from '~/studio/theme';

import type { Bundle } from './bundle';
import { copied } from './builder-steps';
import type { EmojiPack } from './emoji-pack';
import type { FontPack } from './font-pack';
import type { IconPack } from './icon-pack';
import type { Shader } from './shader';
import type { SoundPack } from './sound-pack';

/** The addons the studio builds, each held in a store. */
export type Editable = Theme | IconPack | FontPack | EmojiPack | SoundPack | Shader | Bundle;

/** An edit as it happened: plain copies of the addon around it, and whether it can be undone. */
export type Edited = { before: Editable; after: Editable; recorded: boolean };

type Change = (draft: Editable) => void;
type Write = (change: Change, recorded: boolean) => void;

// Each store's writer, so builders can edit the store they're handed without a second prop.
const writers = new WeakMap<Editable, Write>();

/**
 * Wraps an addon in a store that `edit` can write to.
 * @param value The initial value.
 * @param onEdit Told about every edit.
 * @returns The store, read reactively like the plain object.
 */
export function editable<T extends Editable>(value: T, onEdit?: (edited: Edited) => void): T {
	const [store, set] = createStore<T>(value as NoFn<T>);

	writers.set(store, (change, recorded) => {
		let edited: Edited | undefined;

		set((draft) => {
			const before = onEdit && copied<Editable>(draft);

			change(draft);
			edited = before && { before, after: copied<Editable>(draft), recorded };
		});

		if (edited) {
			onEdit?.(edited);
		}
	});

	return store;
}

function write<T extends Editable>(store: T, change: (draft: T) => void, recorded: boolean) {
	const writer = writers.get(store);

	if (!writer) {
		throw new Error('edit() needs a store made by editable()');
	}

	writer((draft) => {
		change(draft as T);
	}, recorded);
}

/**
 * Writes to a store made by `editable` through a draft.
 * @param store The store.
 * @param change Mutates the draft in place.
 */
export function edit<T extends Editable>(store: T, change: (draft: T) => void): void {
	write(store, change, true);
}

/**
 * Writes to a store like `edit`, for a change nobody made by hand, so undo doesn't stop at it.
 * @param store The store.
 * @param change Mutates the draft in place.
 */
export function amend<T extends Editable>(store: T, change: (draft: T) => void): void {
	write(store, change, false);
}
