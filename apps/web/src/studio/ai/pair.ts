import Anthropic from '@anthropic-ai/sdk';

import { fencedLua } from './pair-tools';

export const PAIR_MODEL = 'claude-opus-5-5';

/**
 * A client that sends requests from the browser straight to Anthropic with the author's key.
 * @param apiKey The author's Anthropic API key, kept in this browser only.
 * @returns The client.
 */
export function pairClient(apiKey: string): Anthropic {
	return new Anthropic({ apiKey, dangerouslyAllowBrowser: true });
}

export type PairStep = {
	kind: 'thought' | 'tool' | 'result' | 'reply' | 'error';
	text: string;
	image?: string;
};

export type PairHooks = {
	search: (query: string) => string;
	run: (source: string) => Promise<string>;
	screen: () => string | null;
	evaluate: (code: string) => Promise<string>;
	step: (step: PairStep) => void;
	signal: AbortSignal;
};

type ToolInput = { query?: string; source?: string; code?: string };

const MOST_ROUNDS = 16;
const MAX_TOKENS = 16_000;
const SYSTEM = `You write astral plugins with the author in the astral addon studio. astral is a native Discord client mod; plugins are a single main.lua in Pluto, a Lua 5.5 dialect (fn for function, $"{x}" interpolation, ?. safe navigation, != for not-equal).

Work like this:
1. Look up every astral.* call you use with search_api before writing it; never guess an API.
2. Write the whole main.lua and load it with run_plugin. Fix every failure and lint error it reports and run again.
3. Check the result with look_at_screen, and use eval_lua to inspect state inside the running plugin.
4. Stop only when the plugin runs cleanly and the screen shows what was asked. Then reply with two or three sentences on what the plugin does; the studio takes the last source you ran as the result.

Settings use astral.settings.*, permissions are inferred from the calls you make. Keep the code small and readable, with no comments.`;

const TOOLS: Anthropic.Beta.BetaTool[] = [
	{
		name: 'search_api',
		description:
			'Searches the astral plugin API manifest. Returns matching paths with their signature and documentation.',
		input_schema: {
			type: 'object',
			properties: {
				query: {
					type: 'string',
					description: 'Words to search for, such as "toast" or "message action"',
				},
			},
			required: ['query'],
			additionalProperties: false,
		},
		strict: true,
	},
	{
		name: 'run_plugin',
		description:
			'Replaces main.lua with this source and restarts it on the simulated phone. Returns lint problems, whether it started, and its log.',
		input_schema: {
			type: 'object',
			properties: { source: { type: 'string', description: 'The complete main.lua' } },
			required: ['source'],
			additionalProperties: false,
		},
		strict: true,
	},
	{
		name: 'look_at_screen',
		description: "Returns a picture of the simulated phone's screen as it is now.",
		input_schema: { type: 'object', properties: {}, required: [], additionalProperties: false },
		strict: true,
	},
	{
		name: 'eval_lua',
		description:
			'Runs Lua inside the running plugin and returns the values it returns, or the error.',
		input_schema: {
			type: 'object',
			properties: {
				code: {
					type: 'string',
					description: 'An expression or statements ending in return',
				},
			},
			required: ['code'],
			additionalProperties: false,
		},
		strict: true,
	},
];

function screenBlock(dataUrl: string): Anthropic.Beta.BetaImageBlockParam {
	return {
		type: 'image',
		source: {
			type: 'base64',
			media_type: 'image/png',
			data: dataUrl.slice(dataUrl.indexOf(',') + 1),
		},
	};
}

async function answer(
	block: Anthropic.Beta.BetaToolUseBlock,
	hooks: PairHooks,
	ran: { source?: string },
): Promise<Anthropic.Beta.BetaToolResultBlockParam> {
	const input = block.input as ToolInput;
	const result = (
		content: Anthropic.Beta.BetaToolResultBlockParam['content'],
		is_error = false,
	) =>
		({
			type: 'tool_result',
			tool_use_id: block.id,
			content,
			is_error,
		}) satisfies Anthropic.Beta.BetaToolResultBlockParam;

	switch (block.name) {
		case 'search_api':
			return result(hooks.search(input.query ?? ''));
		case 'run_plugin': {
			ran.source = input.source ?? '';
			const report = await hooks.run(ran.source);
			hooks.step({ kind: 'result', text: report });

			return result(report);
		}
		case 'look_at_screen': {
			const screen = hooks.screen();
			hooks.step({
				kind: 'result',
				text: screen ? 'The screen' : 'No screen to show.',
				image: screen ?? undefined,
			});

			return screen ? result([screenBlock(screen)]) : result('The phone is off.', true);
		}
		case 'eval_lua': {
			const value = await hooks.evaluate(input.code ?? '');
			hooks.step({ kind: 'result', text: value });

			return result(value, value.startsWith('error: '));
		}
		default:
			return result(`There is no tool named ${block.name}.`, true);
	}
}

function report(content: Anthropic.Beta.BetaContentBlock[], hooks: PairHooks) {
	for (const block of content) {
		if (block.type === 'thinking' && block.thinking) {
			hooks.step({ kind: 'thought', text: block.thinking });
		} else if (block.type === 'text' && block.text.trim()) {
			hooks.step({ kind: 'reply', text: block.text });
		} else if (block.type === 'tool_use') {
			const input = block.input as ToolInput;
			const detail =
				input.query ??
				input.code ??
				(input.source ? `${input.source.split('\n').length} lines` : '');
			hooks.step({ kind: 'tool', text: `${block.name} ${detail}`.trim() });
		}
	}
}

/**
 * Has Claude write a plugin for a request: it looks up the API, runs its code in the sim, looks at the screen and fixes what fails.
 * @param client The Anthropic client, made from the author's own key.
 * @param request What the plugin should do.
 * @param current The main.lua open in the editor, which Claude may build on.
 * @param hooks The studio's side of the tools, and where each step is shown.
 * @returns The last source Claude ran, or undefined when it never ran one.
 */
export async function pairOnPlugin(
	client: Anthropic,
	request: string,
	current: string,
	hooks: PairHooks,
): Promise<string | undefined> {
	const messages: Anthropic.Beta.BetaMessageParam[] = [
		{
			role: 'user',
			content: `${request}\n\nThe editor holds this main.lua now; replace it or build on it:\n\`\`\`lua\n${current}\n\`\`\``,
		},
	];
	const ran: { source?: string } = {};

	for (let round = 0; round < MOST_ROUNDS; round += 1) {
		const response = await client.beta.messages.create(
			{
				model: PAIR_MODEL,
				max_tokens: MAX_TOKENS,
				betas: ['server-side-fallback-2026-07-01'],
				fallbacks: 'default',
				thinking: { type: 'adaptive', display: 'summarized' },
				output_config: { effort: 'high' },
				system: SYSTEM,
				tools: TOOLS,
				messages,
			},
			{ signal: hooks.signal },
		);
		report(response.content, hooks);
		messages.push({ role: 'assistant', content: response.content });

		if (response.stop_reason === 'refusal') {
			const details = response.stop_details;

			hooks.step({
				kind: 'error',
				text:
					(details?.type === 'refusal' && details.explanation) ||
					'Claude declined this request.',
			});

			return ran.source;
		}

		if (response.stop_reason === 'max_tokens') {
			hooks.step({ kind: 'error', text: 'The reply ran out of room before it finished.' });

			return ran.source;
		}

		const calls = response.content.filter((block) => block.type === 'tool_use');

		if (response.stop_reason !== 'tool_use' || calls.length === 0) {
			const text = response.content.find((block) => block.type === 'text');

			return ran.source ?? (text?.type === 'text' ? fencedLua(text.text) : undefined);
		}

		const results = await Promise.all(calls.map((call) => answer(call, hooks, ran)));
		messages.push({ role: 'user', content: results });
	}

	hooks.step({ kind: 'error', text: `Stopped after ${MOST_ROUNDS} rounds.` });

	return ran.source;
}
