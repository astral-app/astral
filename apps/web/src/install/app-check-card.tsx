import { For, Show, createSignal } from 'solid-js';

import type { AppReport } from './app-check';

type ReportProps = { report: AppReport };
type Shown = { report?: AppReport; problem?: string; reading?: string };

const SECOND = 1000;
const VERDICTS = {
	stops: "It won't install or open like this",
	loses: 'It installs, but some things are missing',
	good: 'Ready to install',
};

function runsOut(expires: number | null): string | undefined {
	return expires === null
		? undefined
		: new Date(expires * SECOND).toLocaleDateString(undefined, { dateStyle: 'medium' });
}

/** What the check found: a verdict, who signed the app, then each finding. */
function Report(props: ReportProps) {
	const worst = () => props.report.findings[0]?.level ?? 'good';
	const facts = () =>
		[
			`${props.report.name} ${props.report.version}`,
			props.report.team && `signed by ${props.report.team}`,
			runsOut(props.report.expires) && `until ${runsOut(props.report.expires)}`,
		]
			.filter(Boolean)
			.join(', ');

	return (
		<div class='app-check-report' data-level={worst()}>
			<h4>{VERDICTS[worst()]}</h4>
			<p>{facts()}</p>
			<ul>
				<For each={props.report.findings}>
					{(finding) => (
						<li data-level={finding.level}>
							<strong>{finding.title}</strong>
							<span>{finding.detail}</span>
						</li>
					)}
				</For>
			</ul>
		</div>
	);
}

/**
 * Takes a signed `.ipa`, by choosing or dropping it, and says what will and won't work once it is installed.
 * @returns The section.
 */
export function AppCheckCard() {
	const [shown, setShown] = createSignal<Shown>({});
	const [over, setOver] = createSignal(false);

	async function check(file: File | null | undefined) {
		if (!file) {
			return;
		}

		setShown({ reading: file.name });

		try {
			const { checkApp } = await import('./app-check');
			setShown({ report: await checkApp(file) });
		} catch (error) {
			setShown({ problem: error instanceof Error ? error.message : String(error) });
		}
	}

	return (
		<section class='guide' id='check' aria-labelledby='check-heading'>
			<div class='section-head'>
				<h2 id='check-heading'>Check a signed app</h2>
				<p>
					Signers can leave things out. See what will work before you install. The file
					stays on your device.
				</p>
			</div>

			<label
				class='app-check-drop'
				data-over={over() ? '' : undefined}
				onDragOver={(event) => {
					event.preventDefault();
					setOver(true);
				}}
				onDragLeave={() => setOver(false)}
				onDrop={(event) => {
					event.preventDefault();
					setOver(false);
					void check(event.dataTransfer?.files[0]);
				}}
			>
				<input
					type='file'
					accept='.ipa'
					onChange={(event) => {
						void check(event.currentTarget.files?.[0]);
						event.currentTarget.value = '';
					}}
				/>
				<span>
					{shown().reading
						? `Reading ${shown().reading}…`
						: 'Choose or drop an .ipa file'}
				</span>
			</label>

			<div aria-live='polite'>
				<Show when={shown().problem}>{(problem) => <p>{problem()}</p>}</Show>
				<Show when={shown().report}>{(report) => <Report report={report()} />}</Show>
			</div>
		</section>
	);
}
