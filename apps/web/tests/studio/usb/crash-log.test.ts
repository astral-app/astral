import { expect, test } from 'bun:test';

import { crashesIn, exitsIn } from '../../../src/studio/usb/crash-log';

const LOG = `--------- beginning of crash
12-24 05:00:01.100  4100  4100 E AndroidRuntime: FATAL EXCEPTION: main
12-24 05:00:01.100  4100  4100 E AndroidRuntime: Process: com.other.app, PID: 4100
12-24 05:00:01.100  4100  4100 E AndroidRuntime: java.lang.Error: not ours
12-24 05:01:02.200  5200  5231 E AndroidRuntime: FATAL EXCEPTION: main
12-24 05:01:02.200  5200  5231 E AndroidRuntime: Process: com.discord, PID: 5200
12-24 05:01:02.200  5200  5231 E AndroidRuntime: java.lang.IllegalStateException: no view
12-24 05:01:02.200  5200  5231 E AndroidRuntime: \tat app.Main.start(Main.java:12)
12-24 05:02:03.300  6300  6300 F DEBUG   : *** *** *** *** *** *** *** *** *** *** *** *** *** *** *** ***
12-24 05:02:03.300  6300  6300 F DEBUG   : pid: 6200, tid: 6200, name: com.discord  >>> com.discord <<<
12-24 05:02:03.300  6300  6300 F DEBUG   : signal 11 (SIGSEGV), code 1 (SEGV_MAPERR), fault addr 0x0
12-24 05:02:03.300  6300  6300 F DEBUG   :       #00 pc 00001234  libastral.so`;

const EXITS = `package: com.discord
  Historical Process Exit for uid=10200
        ApplicationExitInfo #0:
          timestamp=2026-12-24 05:02:03.301 pid=6200 realUid=10200
          process=com.discord reason=5 (CRASH(NATIVE)) subreason=0 (UNKNOWN) status=11
          importance=100 pss=0.00 rss=0.00 description=crash state=empty trace=null
        ApplicationExitInfo #1:
          timestamp=2026-12-24 04:00:00.000 pid=6100 realUid=10200
          process=com.discord reason=3 (LOW_MEMORY) subreason=0 (UNKNOWN) status=0
          importance=400 pss=0.00 rss=0.00 description=null state=empty trace=null`;

test("only Discord's crashes are kept, newest first, with their cause as the title", () => {
	const crashes = crashesIn(LOG);

	expect(crashes.map(({ time, title }) => [time, title])).toEqual([
		['12-24 05:02:03.300', 'signal 11 (SIGSEGV), code 1 (SEGV_MAPERR), fault addr 0x0'],
		['12-24 05:01:02.200', 'java.lang.IllegalStateException: no view'],
	]);
	expect(crashes[0]?.text).toContain('libastral.so');
	expect(crashes[1]?.text).toContain('Main.java:12');
	expect(crashesIn('')).toEqual([]);
});

test('the reasons Discord stopped are read from exit-info', () => {
	expect(exitsIn(EXITS)).toEqual([
		{ time: '2026-12-24 05:02:03.301', reason: 'CRASH(NATIVE): crash' },
		{ time: '2026-12-24 04:00:00.000', reason: 'LOW_MEMORY' },
	]);
	expect(exitsIn('No process')).toEqual([]);
});
