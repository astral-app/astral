declare const browser: {
	runtime: {
		getURL(path: string): string;
		sendMessage(message: unknown): Promise<unknown>;
	};
};
