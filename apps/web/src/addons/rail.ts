// The featured rail's motion, after Unbound's featured shelf: a slow drift to the end and back, and a
// fade at whichever edge has more cards past it.

const speed = 24; // pixels per second
const pause = 2500; // rest at each end, in milliseconds
const idle = 4000; // wait after the user scrolls or taps, in milliseconds

/** Starts the drift and the edge fades on a horizontal scroller; returns the cleanup. */
export function animateRail(rail: HTMLElement) {
	const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)");
	let hovered = false;
	let focused = false;
	let direction = 1;
	let restUntil = performance.now() + pause;
	let last = performance.now();
	// Kept as a float, since `scrollLeft` rounds and sub-pixel steps would never add up.
	let position = rail.scrollLeft;
	let frame = 0;

	const shade = () => {
		const max = rail.scrollWidth - rail.clientWidth;
		rail.toggleAttribute("data-fade-start", rail.scrollLeft > 1);
		rail.toggleAttribute("data-fade-end", rail.scrollLeft < max - 1);
	};

	const tick = (now: number) => {
		frame = requestAnimationFrame(tick);
		const max = rail.scrollWidth - rail.clientWidth;
		const elapsed = now - last;
		last = now;
		// Scrolled some other way (a scrollbar, a script): wait, as after any other input.
		if (Math.abs(rail.scrollLeft - position) > 2) restUntil = Math.max(restUntil, now + idle);
		// Picks up from wherever the user left it.
		if (max <= 0 || reducedMotion.matches || hovered || focused || now < restUntil) {
			position = rail.scrollLeft;
			return;
		}
		position = Math.min(Math.max(position + (direction * speed * elapsed) / 1000, 0), max);
		rail.scrollLeft = position;
		if ((direction > 0 && position >= max) || (direction < 0 && position <= 0)) {
			direction = -direction;
			restUntil = now + pause;
		}
	};

	const rest = (ms: number) => () => (restUntil = performance.now() + ms);
	const onInput = rest(idle);
	const onEnter = (event: Event) => {
		if ((event as PointerEvent).pointerType === "mouse") hovered = true;
	};
	const onLeave = (event: Event) => {
		if ((event as PointerEvent).pointerType !== "mouse") return;
		hovered = false;
		rest(pause)();
	};
	const onFocusIn = () => (focused = true);
	const onFocusOut = () => {
		focused = false;
		rest(pause)();
	};

	const listeners: [string, EventListener, AddEventListenerOptions?][] = [
		["scroll", shade, { passive: true }],
		["pointerenter", onEnter],
		["pointerleave", onLeave],
		["pointerdown", onInput],
		["touchmove", onInput, { passive: true }],
		["wheel", onInput, { passive: true }],
		["focusin", onFocusIn],
		["focusout", onFocusOut],
	];
	for (const [type, listener, options] of listeners) rail.addEventListener(type, listener, options);
	const resize = new ResizeObserver(shade);
	resize.observe(rail);
	shade();
	frame = requestAnimationFrame(tick);

	return () => {
		cancelAnimationFrame(frame);
		resize.disconnect();
		for (const [type, listener] of listeners) rail.removeEventListener(type, listener);
	};
}
