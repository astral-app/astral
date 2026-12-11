import { list, type Call, type Interaction, type Report, type SoundEntry } from './report';

export type Happened = { interaction: Interaction; at: number };

export type TimelineEntry = {
	kind: 'log' | 'call' | 'gateway' | 'toast' | 'sheet' | 'alert' | 'sound';
	text: string;
};

export type TimelineStep = { step: number; label: string; at: number; entries: TimelineEntry[] };

function describeInteraction({ kind, ...fields }: Interaction): string {
	const details = Object.entries(fields)
		.filter(([, value]) => value !== undefined && typeof value !== 'object')
		.map(([key, value]) => `${key}=${String(value)}`);

	return [kind.replaceAll('_', ' '), ...details].join(' ');
}

function callText(call: Call): string {
	const args = list(call.args).map((arg) => JSON.stringify(arg));

	return `${call.call}(${args.join(', ')})`;
}

function soundText(entry: SoundEntry): string {
	if (entry.sound) {
		return entry.silenced ? `${entry.sound} silenced` : entry.sound;
	}

	if (entry.stop) {
		return 'stop';
	}

	return entry.speech === undefined ? `play ${entry.file ?? ''}` : `speak ${entry.speech}`;
}

function entriesAt(report: Report, step: number): TimelineEntry[] {
	const logSteps = list(report.log_steps);
	const entries: TimelineEntry[] = [];

	for (const [index, line] of list(report.logs).entries()) {
		if ((logSteps[index] ?? 0) === step) {
			entries.push({ kind: 'log', text: line });
		}
	}

	for (const call of list(report.calls)) {
		if ((call.step ?? 0) === step) {
			entries.push({ kind: 'call', text: callText(call) });
		}
	}

	for (const dispatch of list(report.gateway)) {
		if (dispatch.step === step) {
			entries.push({ kind: 'gateway', text: `${dispatch.type} ${dispatch.outcome}` });
		}
	}

	for (const sound of list(report.sounds)) {
		if (sound.step === step) {
			entries.push({ kind: 'sound', text: soundText(sound) });
		}
	}

	for (const toast of list(report.toasts)) {
		if (toast.step === step) {
			entries.push({
				kind: 'toast',
				text: [toast.title, toast.content].filter(Boolean).join(': '),
			});
		}
	}

	for (const sheet of list(report.sheets)) {
		if (sheet.step === step) {
			entries.push({ kind: 'sheet', text: sheet.spec?.title ?? `sheet ${sheet.id}` });
		}
	}

	for (const alert of list(report.alerts)) {
		if (alert.step === step) {
			entries.push({ kind: 'alert', text: alert.title ?? `alert ${alert.id}` });
		}
	}

	return entries;
}

/**
 * Groups what a run reported by the interaction that caused it.
 * @param report The newest report.
 * @param happened The interactions in the order they ran.
 * @returns One step for the start, then one per interaction.
 */
export function timeline(report: Report | null, happened: Happened[]): TimelineStep[] {
	if (!report) {
		return [];
	}

	const start: TimelineStep = { step: 0, label: 'start', at: 0, entries: entriesAt(report, 0) };
	const steps = happened.map(({ interaction, at }, index) => ({
		step: index + 1,
		label: describeInteraction(interaction),
		at,
		entries: entriesAt(report, index + 1),
	}));

	return [start, ...steps];
}
