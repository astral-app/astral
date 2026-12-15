export type HookHint = { api: string; snippet: string };

type KeywordHint = { words: readonly string[]; hints: readonly HookHint[] };

const KIND_HINTS: Record<string, readonly HookHint[]> = {
	text: [
		{
			api: 'astral.ui.text_transform',
			snippet: 'astral.ui.text_transform(fn(text)\n\treturn text\nend)',
		},
	],
	image: [
		{
			api: 'astral.ui.image_rewrite',
			snippet:
				'astral.ui.image_rewrite("https://cdn.discordapp.com/", fn(url)\n\treturn url\nend)',
		},
	],
	input: [
		{
			api: 'astral.ui.composer_button',
			snippet: 'astral.ui.composer_button("key", { label = "Button" }, fn()\nend)',
		},
	],
};

const KEYWORD_HINTS: readonly KeywordHint[] = [
	{
		words: ['author', 'username'],
		hints: [
			{
				api: 'astral.ui.decorate',
				snippet:
					'astral.ui.decorate(astral.Target.MessageAuthor, fn(node)\n\treturn {}\nend)',
			},
		],
	},
	{
		words: ['message'],
		hints: [
			{
				api: 'astral.ui.message_action',
				snippet: 'astral.ui.message_action("Action", fn(message)\nend)',
			},
			{
				api: 'astral.ui.message_background',
				snippet: 'astral.ui.message_background(fn(message)\n\treturn nil\nend)',
			},
		],
	},
	{
		words: ['channel'],
		hints: [
			{
				api: 'astral.ui.relabel',
				snippet:
					'astral.ui.relabel(astral.Target.ChannelName, fn(node)\n\treturn node.text\nend)',
			},
		],
	},
	{
		words: ['composer', 'chat-input', 'chat_input'],
		hints: [
			{
				api: 'astral.ui.composer',
				snippet: 'astral.ui.composer(fn(text, context)\n\treturn {}\nend)',
			},
		],
	},
];

function insertHint(target: string): HookHint {
	return {
		api: 'astral.ui.insert',
		snippet: `astral.ui.insert("${target}", fn(node)\n\treturn nil\nend)`,
	};
}

/**
 * The hooks that reach a drawn node, each with a snippet to start from.
 * @param kind The node's Phoenix kind.
 * @param target The nearest accessibility id a selector can name.
 * @returns The hints, the insert at that id first.
 */
export function hookHints(kind: string, target: string | undefined): HookHint[] {
	const id = target?.toLowerCase() ?? '';
	const byKeyword = KEYWORD_HINTS.filter((entry) =>
		entry.words.some((word) => id.includes(word)),
	).flatMap((entry) => entry.hints);
	const hints = [
		...(target ? [insertHint(target)] : []),
		...byKeyword,
		...(KIND_HINTS[kind] ?? []),
	];

	return hints.filter(
		(hint, index) => hints.findIndex((other) => other.api === hint.api) === index,
	);
}
