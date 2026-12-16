import { createSignal } from 'solid-js';

const GPU_KEY = 'astral.playground.gpu';

function readGpuMode(): boolean {
	try {
		return localStorage.getItem(GPU_KEY) === 'on';
	} catch {
		return false;
	}
}

const [gpuMode, setGpuModeSignal] = createSignal(readGpuMode());

/** @returns True when the phone screen should be drawn with WebGPU. */
export function gpuDrawing(): boolean {
	return gpuMode() && 'gpu' in navigator;
}

/** @returns True when the browser offers WebGPU. */
export function gpuAvailable(): boolean {
	return 'gpu' in navigator;
}

/**
 * Turns WebGPU drawing of the phone screen on or off, remembered across visits.
 * @param on Whether to draw with WebGPU.
 */
export function setGpuDrawing(on: boolean) {
	setGpuModeSignal(on);

	try {
		localStorage.setItem(GPU_KEY, on ? 'on' : 'off');
	} catch {
		return;
	}
}

/** @returns Whether WebGPU drawing is switched on, whatever the browser supports. */
export function gpuSwitch(): boolean {
	return gpuMode();
}
