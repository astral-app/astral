import { catchUpCheck } from './catch-up';
import { lookAlikeCheck } from './look-alikes';
import { movementCheck } from './movement';
import type { Check } from './verdict';

/** Every check that judges an addon the way a person would. */
export const CHECKS: Check[] = [movementCheck, catchUpCheck, lookAlikeCheck];
