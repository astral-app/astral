const files = new Map<string, string>();

/**
 * Remembers a picture the phone holds in its own storage, such as a plugin's icon.
 * @param path The file's path on the phone.
 * @param url The address this page can load it from.
 */
export function keepPhoneFile(path: string, url: string) {
	const before = files.get(path);

	if (before) {
		URL.revokeObjectURL(before);
	}

	files.set(path, url);
}

/**
 * Finds a picture the phone holds in its own storage.
 * @param path The file's path on the phone.
 * @returns The address this page can load it from, or undefined when the phone has not sent it.
 */
export function phoneFile(path: string): string | undefined {
	return files.get(path);
}
