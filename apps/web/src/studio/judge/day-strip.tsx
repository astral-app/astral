import { For, Show, createMemo, createSignal } from 'solid-js';

import type { Interruption } from '~/studio/engine/rust/phone-judge-day.gen';
import type { Guarded } from '~/studio/engine/rust/phone-judge-guard.gen';
import type { Session } from '~/studio/session';
import { Button } from '~/ui';

import { MOST_IN_A_PART, dayParts, dayVerdicts, spacedOut } from './day';

const LONGEST_MINUTES = 60;

/**
 * A day in ten-minute steps, and how it would look if the addon spoke of each person less often.
 * @param props The session, the interruptions of the day and the line that causes most of them.
 * @returns The strip.
 */
export function DayStrip(props: { session: Session; day: Interruption[]; line?: number }) {
	const [minutes, setMinutes] = createSignal(0);
	const day = createMemo(() => spacedOut(props.day, minutes()));
	const parts = createMemo(() => dayParts(day()));
	const highest = createMemo(() => Math.max(1, ...dayParts(props.day)));

	async function write(line: number) {
		const { control, source } = props.session;
		const spaced = (await control.phone.tool('phone_judge', {
			command: 'space_out',
			source,
			line,
			minutes: minutes(),
		})) as Guarded | null;

		if (spaced) {
			props.session.replaceSource(spaced.source, 'Fewer interruptions');
		}
	}

	return (
		<div class='day-strip'>
			<div
				class='day-strip-parts'
				role='img'
				aria-label={`${day().length} interruptions${dayVerdicts(day()).length > 0 ? ', too many at once' : ''}`}
			>
				<For each={parts()}>
					{(count) => (
						<i
							class={{ flood: count > MOST_IN_A_PART }}
							style={{ height: `${(count / highest()) * 100}%` }}
						/>
					)}
				</For>
			</div>
			<div class='console-row'>
				<label>
					At most one per person every {minutes() === 0 ? 'time' : `${minutes()} minutes`}
					<input
						type='range'
						min='0'
						max={LONGEST_MINUTES}
						value={minutes()}
						onInput={({ currentTarget }) => setMinutes(Number(currentTarget.value))}
					/>
				</label>
				<span class='console-muted'>{day().length} interruptions</span>
				<Show when={minutes() > 0 && props.line}>
					{(line) => (
						<Button variant='secondary' size='sm' onClick={() => void write(line())}>
							Write this into line {line()}
						</Button>
					)}
				</Show>
			</div>
		</div>
	);
}
