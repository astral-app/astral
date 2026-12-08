export type UnsavedChoice = "save" | "discard" | "cancel";
export type NameAnswer = { name: string; collection: string };
export type CollectionOption = { id: string; name: string };

export type DialogRequest =
	| { kind: "name"; title: string; confirm: string; value: string; collections?: CollectionOption[]; collection?: string; resolve: (answer: NameAnswer | null) => void }
	| { kind: "unsaved"; name: string; resolve: (choice: UnsavedChoice) => void }
	| { kind: "confirm"; title: string; message: string; confirm: string; resolve: (confirmed: boolean) => void }
	| { kind: "notice"; title: string; message: string; resolve: (seen: boolean) => void };

type Without<T> = T extends unknown ? Omit<T, "resolve"> : never;

export class Dialogs {
	active = $state<DialogRequest | null>(null);

	private show<T>(request: Without<DialogRequest>, fallback: T): Promise<T> {
		this.dismiss();
		return new Promise<T>((resolve) => {
			this.active = { ...request, resolve: (value: T) => {
				this.fallback = undefined;
				this.active = null;
				resolve(value);
			} } as DialogRequest;
			this.fallback = () => resolve(fallback);
		});
	}

	private fallback?: () => void;

	dismiss() {
		const fallback = this.fallback;
		this.fallback = undefined;
		this.active = null;
		fallback?.();
	}

	askName(request: { title: string; confirm: string; value: string; collections?: CollectionOption[]; collection?: string }): Promise<NameAnswer | null> {
		return this.show({ kind: "name", ...request }, null);
	}

	askUnsaved(name: string): Promise<UnsavedChoice> {
		return this.show({ kind: "unsaved", name }, "cancel");
	}

	confirm(title: string, message: string, confirm: string): Promise<boolean> {
		return this.show({ kind: "confirm", title, message, confirm }, false);
	}

	notify(title: string, message: string): Promise<boolean> {
		return this.show({ kind: "notice", title, message }, true);
	}
}
