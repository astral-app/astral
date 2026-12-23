import { afterEach, describe, expect, test } from 'bun:test';

import {
	ADDON_HELP,
	offlineAvailability,
	offlinePrompt,
	startOfflineSession,
} from '~/studio/ai/offline-model';

const globals = globalThis as { LanguageModel?: unknown };

afterEach(() => {
	delete globals.LanguageModel;
});

describe('offline assistant', () => {
	test('reads a browser without the Prompt API as unavailable', async () => {
		expect(await offlineAvailability()).toBe('unavailable');
	});

	test('primes the model and reports download progress', async () => {
		const created: unknown[] = [];
		globals.LanguageModel = {
			availability: () => Promise.resolve('downloadable'),
			create: (options: {
				initialPrompts: unknown[];
				monitor: (monitor: unknown) => void;
			}) => {
				created.push(options.initialPrompts);
				options.monitor({
					addEventListener: (
						_type: string,
						listener: (event: { loaded: number }) => void,
					) => listener({ loaded: 0.5 }),
				});
				return Promise.resolve({
					promptStreaming: () => new ReadableStream(),
					destroy: () => {},
				});
			},
		};
		const progress: number[] = [];

		expect(await offlineAvailability()).toBe('downloadable');
		await startOfflineSession({
			system: ADDON_HELP,
			progress: (loaded) => progress.push(loaded),
		});

		expect(progress).toEqual([0.5]);
		expect(JSON.stringify(created)).toContain('astral');
	});

	test('grounds the question in the reference, the source and its problems', () => {
		const prompt = offlinePrompt(
			'why does my toast not show?',
			'astral.toasts.success(title, options)',
			'astral.toasts.succeed("hi")',
			[
				{ line: 1, severity: 'error', message: 'astral.toasts.succeed is not in the API' },
				{ line: 1, severity: 'info', message: 'a hint' },
			],
		);

		expect(prompt).toContain('astral.toasts.success(title, options)');
		expect(prompt).toContain('astral.toasts.succeed("hi")');
		expect(prompt).toContain('line 1: astral.toasts.succeed is not in the API');
		expect(prompt).not.toContain('a hint');
		expect(prompt.endsWith('Question: why does my toast not show?')).toBe(true);
	});
});
