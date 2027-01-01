import type { JsonValue } from '~/json';

import type * as Layout from './layout.gen';
import type * as LintCosts from './lint-costs.gen';
import type * as LintFlowEdit from './lint-flow-edit.gen';
import type * as LintPlace from './lint-place.gen';
import type * as LintSyntaxTree from './lint-syntax-tree.gen';

export type AuditedUi = { kind: string; spec: JsonValue };

export type BundleRequest = { id: string; files: Array<string>; manifests: Record<string, string> };

export type BytecodeRequest = { source: string; loads?: number };

export type BytecodeSizes = { source: number; bytecode: number };

export type ClipRequest = { frames: string; width: number; height: number; begins_s: number };

export type CostRequest = { source: string; costs: Array<LintCosts.StageCost> };

export type DiffRequest = { before: string; before_through: number; after: string; after_through: number };

export type DrawRequest = { tree: Layout.Tree; frames: Record<string, Layout.Frame>; inspected?: boolean };

export type FlowEdits = { source: string; edits: Array<LintFlowEdit.Edit> };

export type InputsRequest = { begins_s: number; first: number; frames: number; colors: Array<number>; speed: number; busy: boolean };

export type LayersRequest = { offsets: Array<[number, number]> } & DrawRequest;

export type LintRequest = { source: string; entries?: Array<[string, string]> | null; literals?: Array<[string, string]>; warnings?: Array<string>; error?: string | null; files?: Record<string, string> };

export type LoadedLottie = { id: number; width: number; height: number; start: number; end: number; rate: number };

export type LottieFrame = { id: number; frame: number; width: number; height: number };

export type LottieLoad = { bytes: string };

export type ManifestRequest = { kind: string; folder: string; text: string };

export type PlaceReply = LintPlace.Placed | { refused: string };

export type PlaceRequest = { source: string; offset: number; wants: Array<LintPlace.Want> };

export type PreviewRequest = { kind: string; spec: JsonValue };

export type PrintInput = { tree: LintSyntaxTree.Block; source?: string | null };

export type ReplayRequest = { dump: string; through: number };

export type ScreenRequest = { name: string; through: number };

export type TouchTargetsRequest = { tree: Layout.Tree; frames: Record<string, Layout.Frame>; minimum: number };

export type UiAuditRequest = { source: string; ui: Array<AuditedUi> };
