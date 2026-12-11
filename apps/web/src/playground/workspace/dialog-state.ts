import { createSignal, flush } from 'solid-js';

export type NameAnswer = { name: string; collection: string };
export type CollectionOption = { id: string; name: string };
export type NameRequest = {
	title: string;
	confirm: string;
	value: string;
	collections?: CollectionOption[];
	collection?: string;
};

export type NameDialog = NameRequest & {
	kind: 'name';
	resolve: (answer: NameAnswer | null) => void;
};
export type ConfirmDialog = {
	kind: 'confirm';
	title: string;
	message: string;
	confirm: string;
	resolve: (confirmed: boolean) => void;
};
export type NoticeDialog = {
	kind: 'notice';
	title: string;
	message: string;
	resolve: (seen: boolean) => void;
};
export type DialogRequest = NameDialog | ConfirmDialog | NoticeDialog;

type Without<T> = T extends unknown ? Omit<T, 'resolve'> : never;

/** One question at a time, asked as a dialog and answered as a Promise. */
export class Dialogs {
	private readonly activeSignal = createSignal<DialogRequest | null>(null);
	private fallback?: () => void;

	/** @returns The open dialog's request. */
	get active(): DialogRequest | null {
		return this.activeSignal[0]();
	}

	set active(value: DialogRequest | null) {
		this.activeSignal[1](() => value);
		flush();
	}

	/** Opens a dialog, dismissing any open one, and resolves with its answer or `fallback` when dismissed. */
	private show<T>(request: Without<DialogRequest>, fallback: T): Promise<T> {
		this.dismiss();

		return new Promise<T>((resolve) => {
			const shown = Object.assign({}, request, {
				resolve: (value: T) => {
					this.fallback = undefined;
					this.active = null;
					resolve(value);
				},
			});

			this.active = shown as DialogRequest;
			this.fallback = () => resolve(fallback);
		});
	}

	/** Closes the open dialog with its fallback answer. */
	dismiss() {
		const fallback = this.fallback;

		this.fallback = undefined;
		this.active = null;
		fallback?.();
	}

	/**
	 * Asks for a name, and a collection when there's a choice.
	 * @param request The title, button and starting values.
	 * @returns The answer, or null when cancelled.
	 */
	askName(request: NameRequest): Promise<NameAnswer | null> {
		return this.show({ kind: 'name', ...request }, null);
	}

	/**
	 * Asks to confirm a destructive action.
	 * @param title The question.
	 * @param message What happens.
	 * @param confirm The button that does it.
	 * @returns True when confirmed.
	 */
	confirm(title: string, message: string, confirm: string): Promise<boolean> {
		return this.show({ kind: 'confirm', title, message, confirm }, false);
	}

	/**
	 * Tells the user something, with one button.
	 * @param title The headline.
	 * @param message The detail.
	 * @returns True once seen.
	 */
	notify(title: string, message: string): Promise<boolean> {
		return this.show({ kind: 'notice', title, message }, true);
	}
}
