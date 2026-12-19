import Anthropic from '@anthropic-ai/sdk';
import { expect, test } from 'bun:test';

import { type PairStep, pairOnPlugin } from '~/studio/ai/pair';

type Reply = { stop_reason: string; content: unknown[] };

function scripted(replies: Reply[], seen: unknown[]): Anthropic {
	const fetch = async (_url: string | URL | Request, init?: RequestInit) => {
		seen.push(JSON.parse(String(init?.body)));
		const reply = replies.shift();

		return new Response(
			JSON.stringify({
				id: `msg_${seen.length}`,
				type: 'message',
				role: 'assistant',
				model: 'claude-opus-5-5',
				stop_sequence: null,
				usage: { input_tokens: 1, output_tokens: 1 },
				...reply,
			}),
			{ headers: { 'content-type': 'application/json' } },
		);
	};

	return new Anthropic({
		apiKey: 'test',
		fetch: fetch as typeof globalThis.fetch,
		maxRetries: 0,
	});
}

const call = (id: string, name: string, input: object) => ({ type: 'tool_use', id, name, input });

test('the pair looks up the API, fixes a failed run and returns the last source it ran', async () => {
	const seen: Record<string, unknown>[] = [];
	const client = scripted(
		[
			{ stop_reason: 'tool_use', content: [call('a', 'search_api', { query: 'toast' })] },
			{
				stop_reason: 'tool_use',
				content: [call('b', 'run_plugin', { source: 'astral.toast()' })],
			},
			{
				stop_reason: 'tool_use',
				content: [call('c', 'run_plugin', { source: 'astral.toasts.success("hi")' })],
			},
			{ stop_reason: 'tool_use', content: [call('d', 'look_at_screen', {})] },
			{ stop_reason: 'end_turn', content: [{ type: 'text', text: 'It shows a toast.' }] },
		],
		seen,
	);
	const steps: PairStep[] = [];
	const runs: string[] = [];

	const result = await pairOnPlugin(client, 'show a toast', '', {
		search: (query) => `astral.toasts.success matches ${query}`,
		run: async (source) => {
			runs.push(source);
			return source.includes('toasts')
				? 'The plugin is running.'
				: 'The plugin failed: nil call';
		},
		screen: () => 'data:image/png;base64,AAAA',
		evaluate: async () => '[]',
		step: (step) => steps.push(step),
		signal: new AbortController().signal,
	});

	expect(result).toBe('astral.toasts.success("hi")');
	expect(runs).toHaveLength(2);
	expect(seen).toHaveLength(5);
	expect(seen[0]).toMatchObject({
		model: 'claude-opus-5-5',
		fallbacks: 'default',
		thinking: { type: 'adaptive' },
	});

	const messages = seen[2].messages as { role: string; content: { content: string }[] }[];
	expect(messages.at(-1)?.content[0].content).toBe('The plugin failed: nil call');

	const screen = (seen[4].messages as { content: { content: { type: string }[] }[] }[]).at(-1);
	expect(screen?.content[0].content[0].type).toBe('image');
	expect(steps.at(-1)).toEqual({ kind: 'reply', text: 'It shows a toast.' });
});

test('a refusal ends the pair with the last source it ran', async () => {
	const client = scripted(
		[
			{ stop_reason: 'tool_use', content: [call('a', 'run_plugin', { source: 'print(1)' })] },
			{ stop_reason: 'refusal', content: [] },
		],
		[],
	);
	const steps: PairStep[] = [];

	const result = await pairOnPlugin(client, 'x', '', {
		search: () => '',
		run: async () => 'The plugin is running.',
		screen: () => null,
		evaluate: async () => '',
		step: (step) => steps.push(step),
		signal: new AbortController().signal,
	});

	expect(result).toBe('print(1)');
	expect(steps.at(-1)?.kind).toBe('error');
});
