import type { Problem } from '~/studio/engine/tools';

export type ModelAvailability = 'unavailable' | 'downloadable' | 'downloading' | 'available';

type Prompt = { role: 'system' | 'user' | 'assistant'; content: string };

type DownloadMonitor = {
	addEventListener(type: 'downloadprogress', listener: (event: { loaded: number }) => void): void;
};

export type OfflineSession = {
	promptStreaming(input: string, options?: { signal?: AbortSignal }): ReadableStream<string>;
	prompt(
		input: string,
		options?: { signal?: AbortSignal; responseConstraint?: object },
	): Promise<string>;
	destroy(): void;
};

type LanguageModelApi = {
	availability(): Promise<ModelAvailability>;
	create(options: {
		initialPrompts: Prompt[];
		signal?: AbortSignal;
		monitor?: (monitor: DownloadMonitor) => void;
	}): Promise<OfflineSession>;
};

const MAX_SOURCE_CHARACTERS = 6000;
const MAX_PROBLEMS = 12;

/** What makes the on-device model an assistant for astral addons. */
export const ADDON_HELP = `You help people write astral addons in the astral addon studio. astral plugins are written in Pluto, a Lua 5.5 dialect, against the astral API. Answer briefly and concretely. Only use API functions from the reference you are given; if the reference does not cover something, say so instead of guessing. Show code in Lua fenced blocks.`;

function api(): LanguageModelApi | undefined {
	const found = (globalThis as { LanguageModel?: LanguageModelApi }).LanguageModel;

	return found && typeof found.availability === 'function' ? found : undefined;
}

/**
 * Whether this browser can answer with an on-device model, and whether it must download one first.
 * @returns The model's state, `unavailable` when the browser has no Prompt API.
 */
export async function offlineAvailability(): Promise<ModelAvailability> {
	const model = api();

	if (!model) {
		return 'unavailable';
	}

	try {
		return await model.availability();
	} catch {
		return 'unavailable';
	}
}

/**
 * Starts an on-device model session, downloading the model when needed.
 * @param options What the model is told first, who hears how much has downloaded from 0 to 1, and what cancels it.
 * @returns The session.
 */
export async function startOfflineSession({
	system,
	progress,
	signal,
}: {
	system: string;
	progress: (loaded: number) => void;
	signal?: AbortSignal;
}): Promise<OfflineSession> {
	const model = api();

	if (!model) {
		throw new Error('This browser has no on-device model.');
	}

	return model.create({
		initialPrompts: [{ role: 'system', content: system }],
		signal,
		monitor: (monitor) =>
			monitor.addEventListener('downloadprogress', (event) => progress(event.loaded)),
	});
}

/**
 * The question with what the model needs to answer it: matching API reference, the addon's source and its problems.
 * @param question What the person asked.
 * @param reference The API entries that match the question.
 * @param source The addon's source.
 * @param problems Its lint problems.
 * @returns The prompt.
 */
export function offlinePrompt(
	question: string,
	reference: string,
	source: string,
	problems: Problem[],
): string {
	const clipped =
		source.length > MAX_SOURCE_CHARACTERS
			? `${source.slice(0, MAX_SOURCE_CHARACTERS)}\n-- (cut)`
			: source;
	const listed = problems
		.filter((problem) => problem.severity !== 'info')
		.slice(0, MAX_PROBLEMS)
		.map((problem) => `line ${problem.line}: ${problem.message}`);

	return [
		`API reference:\n${reference || '(nothing in the reference matches)'}`,
		`The addon's source:\n\`\`\`lua\n${clipped}\n\`\`\``,
		listed.length > 0
			? `Problems the studio found:\n${listed.join('\n')}`
			: 'The studio found no problems.',
		`Question: ${question}`,
	].join('\n\n');
}
