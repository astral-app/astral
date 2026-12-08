import createPluto from "./pluto.js";

let warningSink = () => {};

export function setWarningSink(sink) {
	warningSink = sink;
}

export const engine = await createPluto({ printErr: (line) => warningSink(line) });
