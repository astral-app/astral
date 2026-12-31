import type { Flow } from '~/studio/flow/engine';

export const botCheck: Flow = {
	lanes: [
		{
			pointer: '',
			kind: 'setup',
			title: 'When the plugin starts',
			category: 'Start',
			fields: [],
			saved_as: null,
			branches: [
				{
					label: '',
					block: '',
					end: 1,
					inputs: [],
					condition: null,
					steps: [],
				},
			],
			code: '',
		},
		{
			pointer: '/statements/0',
			kind: 'trigger',
			title: 'When message happens',
			category: 'Events',
			fields: [
				{
					pointer: '/statements/0/call/arguments/0',
					label: 'Event',
					control: 'choice',
					text: 'message',
					parts: [],
					code: 'astral.Event.Message',
					note: '',
					choices: [],
					fields: [],
					missing: [],
					removable: false,
				},
				{
					pointer: '/statements/0/call/arguments/2',
					label: 'Types',
					control: 'absent',
					text: '',
					parts: [],
					code: '',
					note: 'gateway event types to receive, such as `astral.DispatchType.MessageCreate`',
					choices: [],
					fields: [],
					missing: [
						{
							label: 'Types',
							note: 'gateway event types to receive, such as `astral.DispatchType.MessageCreate`',
							mode: 'argument',
							pointer: '/statements/0/call/arguments/2',
							lua: '""',
						},
					],
					removable: false,
				},
			],
			saved_as: null,
			branches: [
				{
					label: 'Callback',
					block: '/statements/0/call/arguments/1/function/body',
					end: 3,
					inputs: [
						{
							name: 'message',
							label: 'message',
							kind: 'any',
						},
					],
					condition: null,
					steps: [
						{
							pointer: '/statements/0/call/arguments/1/function/body/statements/0',
							index: 0,
							at: 52,
							lines: [2, 2],
							checks: [],
							kind: 'save',
							title: 'Save as author',
							category: 'Logic',
							summary: 'message › author',
							fields: [
								{
									pointer:
										'/statements/0/call/arguments/1/function/body/statements/0/bindings/0/name',
									label: 'Name',
									control: 'name',
									text: 'author',
									parts: [],
									code: 'author',
									note: '',
									choices: [],
									fields: [],
									missing: [],
									removable: false,
								},
								{
									pointer:
										'/statements/0/call/arguments/1/function/body/statements/0/values/0',
									label: 'Value',
									control: 'value',
									text: 'message › author',
									parts: [],
									code: 'message.author',
									note: '',
									choices: [],
									fields: [],
									missing: [],
									removable: false,
								},
							],
							branches: [],
							values: [
								{
									label: 'message',
									code: 'message',
								},
								{
									label: 'my user ID',
									code: 'astral.discord.me()',
								},
							],
							code: 'local author = message.author',
						},
						{
							pointer: '/statements/0/call/arguments/1/function/body/statements/1',
							index: 1,
							at: 83,
							lines: [3, 8],
							checks: [86, 145],
							kind: 'router',
							title: 'Check',
							category: 'Logic',
							summary: 'author › bot is yes',
							fields: [],
							branches: [
								{
									label: 'If',
									block: '/statements/0/call/arguments/1/function/body/statements/1/branches/0/body',
									end: 1,
									inputs: [],
									condition: {
										pointer:
											'/statements/0/call/arguments/1/function/body/statements/1/branches/0/condition',
										label: 'Condition',
										control: 'compare',
										text: 'author › bot is yes',
										parts: [],
										code: 'author.bot == true',
										note: '',
										choices: [],
										fields: [
											{
												pointer:
													'/statements/0/call/arguments/1/function/body/statements/1/branches/0/condition/left',
												label: 'Value',
												control: 'value',
												text: 'author › bot',
												parts: [],
												code: 'author.bot',
												note: '',
												choices: [],
												fields: [],
												missing: [],
												removable: false,
											},
											{
												pointer:
													'/statements/0/call/arguments/1/function/body/statements/1/branches/0/condition/operator',
												label: 'Test',
												control: 'operator',
												text: 'is',
												parts: [],
												code: '==',
												note: '',
												choices: [],
												fields: [],
												missing: [],
												removable: false,
											},
											{
												pointer:
													'/statements/0/call/arguments/1/function/body/statements/1/branches/0/condition/right',
												label: 'Compared with',
												control: 'toggle',
												text: 'true',
												parts: [],
												code: 'true',
												note: '',
												choices: [],
												fields: [],
												missing: [],
												removable: false,
											},
										],
										missing: [],
										removable: false,
									},
									steps: [
										{
											pointer:
												'/statements/0/call/arguments/1/function/body/statements/1/branches/0/body/statements/0',
											index: 0,
											at: 112,
											lines: [4, 4],
											checks: [],
											kind: 'action',
											title: 'Show a toast',
											category: 'Screen',
											summary: 'a bot · ',
											fields: [
												{
													pointer:
														'/statements/0/call/arguments/1/function/body/statements/1/branches/0/body/statements/0/call/arguments/0',
													label: 'Title',
													control: 'text',
													text: 'a bot',
													parts: [
														{
															part: 'text',
															text: 'a bot',
														},
													],
													code: "'a bot'",
													note: '',
													choices: [],
													fields: [],
													missing: [],
													removable: false,
												},
												{
													pointer:
														'/statements/0/call/arguments/1/function/body/statements/1/branches/0/body/statements/0/call/arguments/1',
													label: 'Content',
													control: 'absent',
													text: '',
													parts: [],
													code: '',
													note: '',
													choices: [],
													fields: [],
													missing: [
														{
															label: 'Content',
															note: '',
															mode: 'argument',
															pointer:
																'/statements/0/call/arguments/1/function/body/statements/1/branches/0/body/statements/0/call/arguments/1',
															lua: '"Content"',
														},
													],
													removable: false,
												},
											],
											branches: [],
											values: [
												{
													label: 'author',
													code: 'author',
												},
												{
													label: 'message',
													code: 'message',
												},
												{
													label: 'my user ID',
													code: 'astral.discord.me()',
												},
											],
											code: "astral.ui.toast('a bot')",
										},
									],
								},
								{
									label: 'Or if',
									block: '/statements/0/call/arguments/1/function/body/statements/1/branches/1/body',
									end: 2,
									inputs: [],
									condition: {
										pointer:
											'/statements/0/call/arguments/1/function/body/statements/1/branches/1/condition',
										label: 'Condition',
										control: 'compare',
										text: 'author › ID is “7”',
										parts: [],
										code: "author.id == '7'",
										note: '',
										choices: [],
										fields: [
											{
												pointer:
													'/statements/0/call/arguments/1/function/body/statements/1/branches/1/condition/left',
												label: 'Value',
												control: 'value',
												text: 'author › ID',
												parts: [],
												code: 'author.id',
												note: '',
												choices: [],
												fields: [],
												missing: [],
												removable: false,
											},
											{
												pointer:
													'/statements/0/call/arguments/1/function/body/statements/1/branches/1/condition/operator',
												label: 'Test',
												control: 'operator',
												text: 'is',
												parts: [],
												code: '==',
												note: '',
												choices: [],
												fields: [],
												missing: [],
												removable: false,
											},
											{
												pointer:
													'/statements/0/call/arguments/1/function/body/statements/1/branches/1/condition/right',
												label: 'Compared with',
												control: 'text',
												text: '7',
												parts: [
													{
														part: 'text',
														text: '7',
													},
												],
												code: "'7'",
												note: '',
												choices: [],
												fields: [],
												missing: [],
												removable: false,
											},
										],
										missing: [],
										removable: false,
									},
									steps: [
										{
											pointer:
												'/statements/0/call/arguments/1/function/body/statements/1/branches/1/body/statements/0',
											index: 0,
											at: 169,
											lines: [6, 6],
											checks: [],
											kind: 'action',
											title: 'Show a toast',
											category: 'Screen',
											summary: 'me · ',
											fields: [
												{
													pointer:
														'/statements/0/call/arguments/1/function/body/statements/1/branches/1/body/statements/0/call/arguments/0',
													label: 'Title',
													control: 'text',
													text: 'me',
													parts: [
														{
															part: 'text',
															text: 'me',
														},
													],
													code: "'me'",
													note: '',
													choices: [],
													fields: [],
													missing: [],
													removable: false,
												},
												{
													pointer:
														'/statements/0/call/arguments/1/function/body/statements/1/branches/1/body/statements/0/call/arguments/1',
													label: 'Content',
													control: 'absent',
													text: '',
													parts: [],
													code: '',
													note: '',
													choices: [],
													fields: [],
													missing: [
														{
															label: 'Content',
															note: '',
															mode: 'argument',
															pointer:
																'/statements/0/call/arguments/1/function/body/statements/1/branches/1/body/statements/0/call/arguments/1',
															lua: '"Content"',
														},
													],
													removable: false,
												},
											],
											branches: [],
											values: [
												{
													label: 'author',
													code: 'author',
												},
												{
													label: 'message',
													code: 'message',
												},
												{
													label: 'my user ID',
													code: 'astral.discord.me()',
												},
											],
											code: "astral.ui.toast('me')",
										},
										{
											pointer:
												'/statements/0/call/arguments/1/function/body/statements/1/branches/1/body/statements/1',
											index: 1,
											at: 193,
											lines: [7, 7],
											checks: [],
											kind: 'finish',
											title: 'Stop here',
											category: 'Logic',
											summary: '',
											fields: [],
											branches: [],
											values: [
												{
													label: 'author',
													code: 'author',
												},
												{
													label: 'message',
													code: 'message',
												},
												{
													label: 'my user ID',
													code: 'astral.discord.me()',
												},
											],
											code: 'return',
										},
									],
								},
							],
							values: [
								{
									label: 'author',
									code: 'author',
								},
								{
									label: 'message',
									code: 'message',
								},
								{
									label: 'my user ID',
									code: 'astral.discord.me()',
								},
							],
							code: "if author.bot == true then\n\tastral.ui.toast('a bot')\nelseif author.id == '7' then\n\tastral.ui.toast('me')\n\treturn\nend",
						},
						{
							pointer: '/statements/0/call/arguments/1/function/body/statements/2',
							index: 2,
							at: 206,
							lines: [9, 9],
							checks: [],
							kind: 'action',
							title: 'Show a toast',
							category: 'Screen',
							summary: 'done · ',
							fields: [
								{
									pointer:
										'/statements/0/call/arguments/1/function/body/statements/2/call/arguments/0',
									label: 'Title',
									control: 'text',
									text: 'done',
									parts: [
										{
											part: 'text',
											text: 'done',
										},
									],
									code: "'done'",
									note: '',
									choices: [],
									fields: [],
									missing: [],
									removable: false,
								},
								{
									pointer:
										'/statements/0/call/arguments/1/function/body/statements/2/call/arguments/1',
									label: 'Content',
									control: 'absent',
									text: '',
									parts: [],
									code: '',
									note: '',
									choices: [],
									fields: [],
									missing: [
										{
											label: 'Content',
											note: '',
											mode: 'argument',
											pointer:
												'/statements/0/call/arguments/1/function/body/statements/2/call/arguments/1',
											lua: '"Content"',
										},
									],
									removable: false,
								},
							],
							branches: [],
							values: [
								{
									label: 'author',
									code: 'author',
								},
								{
									label: 'message',
									code: 'message',
								},
								{
									label: 'my user ID',
									code: 'astral.discord.me()',
								},
							],
							code: "astral.ui.toast('done')",
						},
					],
				},
			],
			code: "astral.events.on(astral.Event.Message, fn(message)\n\tlocal author = message.author\n\tif author.bot == true then\n\t\tastral.ui.toast('a bot')\n\telseif author.id == '7' then\n\t\tastral.ui.toast('me')\n\t\treturn\n\tend\n\tastral.ui.toast('done')\nend)",
		},
	],
};
