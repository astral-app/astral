import { createSignal } from 'solid-js';

const RADIANS = Math.PI / 180;
const MS_PER_SECOND = 1000;
const SHAKE_MS = 700;
const SHAKE_FORCE = 2.2;
const SHAKES_PER_SECOND = 5;

export type Axes = { x: number; y: number; z: number };

export type Tilt = { pitch: number; roll: number };

export type MotionReading = { at: number; gravity: Axes; acceleration: Axes; rotation: Axes };

export const UPRIGHT: Tilt = { pitch: 90, roll: 0 };
export const STEEPEST_PITCH = 90;
export const STEEPEST_ROLL = 90;

const [tilt, setTilt] = createSignal<Tilt>(UPRIGHT);
const [motionRate, setMotionRate] = createSignal(0);

export {
	/** How the phone is held, in degrees. */
	tilt,
	/** Sets how the phone is held, in degrees. */
	setTilt,
	/** How many motion readings a second the addon asks for, 0 when it does not listen. */
	motionRate,
};

/**
 * Turns the phone, keeping the angle that is left out.
 * @param change The new angles, in degrees.
 */
export function turn(change: Partial<Tilt>) {
	setTilt((held) => ({ ...held, ...change }));
}

/**
 * The direction gravity pulls in for a phone held this way.
 * @param held How the phone is held, in degrees.
 * @returns Gravity in g, x to the right, y up and z out of the screen.
 */
export function gravityOf(held: Tilt): Axes {
	const roll = held.roll * RADIANS;
	const pitch = held.pitch * RADIANS;
	const x = Math.sin(roll);
	const y = -Math.sin(pitch) * Math.cos(roll);
	const z = -Math.cos(pitch) * Math.cos(roll);

	return { x, y, z };
}

/**
 * The turn between two ways of holding the phone, as a gyroscope reports it.
 * @param from The earlier tilt, in degrees.
 * @param to The later tilt, in degrees.
 * @param elapsedMs The time between them.
 * @returns The rotation in radians per second.
 */
export function rotationBetween(from: Tilt, to: Tilt, elapsedMs: number): Axes {
	const perSecond = (RADIANS * MS_PER_SECOND) / Math.max(1, elapsedMs);

	return {
		x: (to.pitch - from.pitch) * perSecond,
		y: (to.roll - from.roll) * perSecond,
		z: 0,
	};
}

let timer: ReturnType<typeof setInterval> | undefined;
let shakenAt = Number.NEGATIVE_INFINITY;
let last: { at: number; held: Tilt } | undefined;

/** Shakes the phone from side to side for a moment. */
export function shake() {
	shakenAt = performance.now();
}

function follow(event: DeviceOrientationEvent) {
	if (event.beta !== null && event.gamma !== null) {
		setTilt({ pitch: event.beta, roll: event.gamma });
	}
}

function read(): MotionReading {
	const at = performance.now();
	const held = tilt();
	const since = at - shakenAt;
	const swing = Math.sin((since / MS_PER_SECOND) * SHAKES_PER_SECOND * 2 * Math.PI);
	const rotation = last ? rotationBetween(last.held, held, at - last.at) : { x: 0, y: 0, z: 0 };

	last = { at, held };

	return {
		at,
		gravity: gravityOf(held),
		acceleration: { x: since < SHAKE_MS ? swing * SHAKE_FORCE : 0, y: 0, z: 0 },
		rotation,
	};
}

/**
 * Starts, changes or stops the readings the simulated phone gets. In a browser on a phone they follow the
 * real one.
 * @param rate Readings a second, 0 to stop.
 * @param send Hands a reading to the simulated phone.
 */
export function listenToMotion(rate: number, send: (reading: MotionReading) => void) {
	clearInterval(timer);
	window.removeEventListener('deviceorientation', follow);
	last = undefined;
	setMotionRate(rate);

	if (rate > 0) {
		window.addEventListener('deviceorientation', follow);
		timer = setInterval(() => send(read()), MS_PER_SECOND / rate);
	}
}
