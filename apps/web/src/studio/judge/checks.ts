import { catchUpCheck } from './catch-up';
import { dayCheck } from './day';
import { deadTapCheck } from './dead-taps';
import { draftCheck } from './drafts';
import { lookAlikeCheck } from './look-alike';
import { modeCheck } from './modes';
import { movementCheck } from './movement';
import { oldInformationCheck } from './old-information';
import type { Check } from './verdict';

/** Every check that judges an addon the way a person would. */
export const CHECKS: Check[] = [
	movementCheck,
	catchUpCheck,
	lookAlikeCheck,
	deadTapCheck,
	oldInformationCheck,
	modeCheck,
	draftCheck,
	dayCheck,
];
