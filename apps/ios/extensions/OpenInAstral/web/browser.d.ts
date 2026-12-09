type StorageValues = Record<string, unknown>;

declare const browser: {
	runtime: {
		getURL(path: string): string;
		sendMessage(message: unknown): Promise<unknown>;
		sendNativeMessage(message: unknown): Promise<unknown>;
		onMessage: {
			addListener(listener: (message: unknown) => Promise<unknown> | undefined): void;
		};
	};
	storage: {
		local: {
			get(defaults: StorageValues): Promise<StorageValues>;
			set(values: StorageValues): Promise<void>;
		};
	};
};
