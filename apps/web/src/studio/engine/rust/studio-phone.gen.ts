import type { JsonValue } from '~/json';

import type * as LuaCallbacks from './lua-callbacks.gen';
import type * as LuaPins from './lua-pins.gen';
import type * as PhoneChain from './phone-chain.gen';
import type * as PhoneDataPackage from './phone-data-package.gen';
import type * as PhoneDevice from './phone-device.gen';
import type * as PhoneHar from './phone-har.gen';
import type * as PhoneHunt from './phone-hunt.gen';
import type * as PhoneHuntEffect from './phone-hunt-effect.gen';
import type * as PhoneHuntPlace from './phone-hunt-place.gen';
import type * as PhoneHuntShorten from './phone-hunt-shorten.gen';
import type * as PhoneJournal from './phone-journal.gen';
import type * as PhoneJudge from './phone-judge.gen';
import type * as PhoneJudgeCatchUp from './phone-judge-catch-up.gen';
import type * as PhoneJudgeGuard from './phone-judge-guard.gen';
import type * as PhoneJudgeLookAlike from './phone-judge-look-alike.gen';
import type * as PhoneJudgeMovement from './phone-judge-movement.gen';
import type * as PhoneJudgeTrial from './phone-judge-trial.gen';
import type * as PhonePinned from './phone-pinned.gen';
import type * as PhoneScenario from './phone-scenario.gen';
import type * as PhoneSilence from './phone-silence.gen';
import type * as PhoneSimulatorObjects from './phone-simulator-objects.gen';
import type * as PhoneTimeline from './phone-timeline.gen';
import type * as PhoneTimelinePlay from './phone-timeline-play.gen';
import type * as PhoneTogether from './phone-together.gen';
import type * as PhoneWalk from './phone-walk.gen';
import type * as WorldCrowd from './world-crowd.gen';
import type * as WorldObjects from './world-objects.gen';

export type AddonTestCommand = { command: 'begin'; addon: string; file: string; source: string } | { command: 'stop' };

export type BothPhones = { left: PhoneTogether.Added; right: PhoneTogether.Added; same_language: boolean };

export type BridgeRequest = { after?: number };

export type BuildPalette = { palette?: string | null };

export type CaughtCall = { call: LuaPins.Call | null; problem: string | null; is_waiting: boolean };

export type ChaosJob = { seed?: number | null };

export type Crawl = { now: number };

export type CrowdJob = { seed?: number | null; pace?: WorldCrowd.Pace; model?: boolean };

export type DataPackage = { files: PhoneDataPackage.Files; server?: string | null };

export type Edited = { text: string; timeline: PhoneTimeline.Timeline };

export type HarJob = { kind: 'export' } | { kind: 'clear' } | { kind: 'load'; har: JsonValue } | { kind: 'stop_replay' } | { kind: 'list' } | { kind: 'body'; id: number } | { kind: 'keep'; answers: Array<PhoneHar.KeptAnswer> };

export type HarReply = JsonValue | { answers: number } | Array<PhoneHar.Exchange> | string | null | null;

export type HuntCommand = { command: 'screens' } | { command: 'begin'; plugin: string; seed: number; known?: Array<PhoneHunt.Attempt>; tests?: Array<TestFile> } | { command: 'learned' } | { command: 'step'; trials: number } | { command: 'replay'; plugin: string; attempt: PhoneHunt.Attempt } | { command: 'prepare'; plugin: string; attempt: PhoneHunt.Attempt; place: PhoneHuntPlace.Place } | { command: 'act'; plugin: string; deed: PhoneHunt.Deed } | { command: 'finish' } | { command: 'outline'; plugin: string; contrasts: Array<PhoneHuntEffect.Contrast> } | { command: 'test'; attempt: PhoneHunt.Attempt; problem: string } | { command: 'shorten'; plugin: string; attempt: PhoneHunt.Attempt } | { command: 'shorten_more'; tries: number };

export type HuntReply = Array<string> | PhoneHunt.Report | Array<PhoneHunt.Attempt> | HuntedTest | PhoneHuntShorten.Shortened | Array<number> | PhoneHunt.Attempt | null;

export type HuntedTest = { on_phone: boolean; text: string; missed: Array<string> };

export type InstalledApps = { apps: Array<PhoneDevice.App> };

export type JournalReply = Array<PhoneJournal.Listed> | PhoneJournal.Look | null | PhoneChain.Chain | PhoneScenario.Written;

export type JudgeCommand = { command: 'expect_rest' } | { command: 'end_rest' } | { command: 'resting_timers'; source: string } | { command: 'fall_behind' } | { command: 'catch_up' } | { command: 'look_alike' } | { command: 'made_at'; addon: string; offset: number } | { command: 'makers'; nodes: Array<number> } | { command: 'try'; addon: string; trial: PhoneJudgeTrial.Trial } | { command: 'go_on'; steps: number } | { command: 'tap_once'; source: string; line: number } | { command: 'space_out'; source: string; line: number; minutes: number };

export type JudgeReply = PhoneJudgeMovement.Movements | null | Array<PhoneJudgeGuard.Guarded> | PhoneJudgeCatchUp.CatchUp | null | Array<PhoneJudgeLookAlike.LookAlike> | Array<number> | Array<PhoneJudge.Maker> | PhoneJudgeTrial.Tried | PhoneJudgeGuard.Guarded | null | null;

export type LineJob = { request: number; text?: string | null };

export type ObjectCommand = { command: 'at'; nodes: Array<number> } | { command: 'read'; places: Array<WorldObjects.ObjectPlace> } | { command: 'edit'; change: PhoneSimulatorObjects.ObjectChange } | { command: 'undo' } | { command: 'showing'; place: WorldObjects.ObjectPlace };

export type ObjectReply = ReadObjects | Array<number> | boolean | null;

export type PaletteTokens = { tokens: number };

export type PinCommand = { command: 'functions'; source: string } | { command: 'wait'; chunk: string; line: number; parameters: Array<string> } | { command: 'caught' } | { command: 'forget' } | { command: 'make'; pinned: PhonePinned.Pinned } | { command: 'test'; pinned: PhonePinned.Pinned };

export type PinReply = Array<LuaPins.Function> | CaughtCall | PhonePinned.Made | string | null;

export type ReadObjects = { objects: Array<WorldObjects.Object>; can_undo: boolean };

export type Recall = { kind: 'list'; after: number } | { kind: 'look'; moment: number } | { kind: 'chain'; moment: number } | { kind: 'scenario'; name: string; folder: string; from: number; to: number } | { kind: 'plugin_test'; plugin: string; from: number; to: number };

export type SilenceCommand = { command: 'callbacks'; source: string } | { command: 'leading'; moment: number } | { command: 'explain'; question: PhoneSilence.Question } | { command: 'walk'; way: PhoneWalk.Way };

export type SilenceReply = Array<LuaCallbacks.Handler> | PhoneSilence.Replay | PhoneSilence.Silence | PhoneWalk.Walk;

export type Style = { theme: string; shader: string; emoji: string };

export type TestFile = { file: string; source: string };

export type TimelineCommand = { command: 'read'; text: string } | { command: 'edit'; text: string; edit: PhoneTimeline.Edit } | { command: 'play'; text: string; plugin: string } | { command: 'progress' } | { command: 'stop' };

export type TimelineReply = Edited | PhoneTimelinePlay.Progress | null;

export type TogetherCommand = { command: 'lead'; on: boolean } | { command: 'follow'; step: PhoneTogether.Step; same_language: boolean } | { command: 'added'; plugin: string };

export type ViewAs = { roles?: Array<string> | null };
