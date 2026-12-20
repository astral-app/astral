declare const browser: {
	i18n: {
		getMessage(name: string): string;
	};
	runtime: {
		getURL(path: string): string;
		sendMessage(message: unknown): Promise<unknown>;
	};
};
