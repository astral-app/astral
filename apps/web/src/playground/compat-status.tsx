import { For, createMemo } from 'solid-js';
import { compat } from 'virtual:astral-docs/compat';

import discordBuild from './discord-build.toml';

type Status = (typeof compat)[number];

type Uses = { patches: boolean; network: boolean; presses: boolean };

type ChannelReport = { channel: string; problems: string[]; builds: string[] };

const CHANNELS = ['stable', 'beta', 'alpha'];
const NETWORK_HOOKS = new Set(['Cronet', 'Phoenix shaded OkHttp']);
const PRESS_HOOKS = new Set(['press']);

function usesOf(source: string): Uses {
	return {
		patches: /astral\.ui\.(patch|insert|decorate)|astral\.messages\.(decorate|insert)/.test(
			source,
		),
		network: /astral\.(http|network)\.|astral\.Event\.Gateway/.test(source),
		presses: /astral\.ui\.press/.test(source),
	};
}

function relevantHook(name: string, uses: Uses): boolean {
	if (NETWORK_HOOKS.has(name)) {
		return uses.network;
	}

	return PRESS_HOOKS.has(name) ? uses.presses : true;
}

function problemsOf(status: Status, uses: Uses): string[] {
	const platform = status.platform === 'ios' ? 'iOS' : 'Android';

	if (!status.supported) {
		return [`${platform} ${status.build} is not supported`];
	}

	const problems = status.missingHooks
		.filter((name) => relevantHook(name, uses))
		.map((name) => `${platform} ${status.build}: ${name} not found`);

	if (uses.patches && status.missingProperties.length) {
		problems.push(
			`${platform} ${status.build}: wire properties not found: ${status.missingProperties.join(', ')}`,
		);
	}

	return problems;
}

function reports(source: string): ChannelReport[] {
	const uses = usesOf(source);

	return CHANNELS.map((channel) => {
		const scans = compat.filter((status) => status.channel === channel);

		return {
			channel,
			problems: scans.flatMap((status) => problemsOf(status, uses)),
			builds: scans.map(
				(status) => `${status.platform === 'ios' ? 'iOS' : 'Android'} ${status.build}`,
			),
		};
	}).filter((report) => report.builds.length > 0);
}

/**
 * Whether the hooks this plugin relies on were found in the newest Discord build of each channel.
 * @param props The plugin's source.
 * @returns One mark per channel.
 */
export function CompatStatus(props: { source: string }) {
	const channels = createMemo(() => reports(props.source));

	return (
		<span class='compat-status' aria-label='Discord compatibility'>
			<For each={channels()}>
				{(report) => (
					<a
						class={['compat-channel', { broken: report.problems.length > 0 }]}
						href='/docs/developer/discord-compatibility'
						target='_blank'
						rel='noopener'
						title={
							report.problems.length
								? report.problems.join('\n')
								: `The hooks this plugin uses were found in ${report.builds.join(' and ')}`
						}
					>
						{report.channel} {report.problems.length ? '✕' : '✓'}
					</a>
				)}
			</For>
			<span
				class='compat-channel'
				title={`The simulated phone follows Discord ${discordBuild.ios.version} (${discordBuild.ios.build})`}
			>
				phone {discordBuild.ios.version}
			</span>
		</span>
	);
}
