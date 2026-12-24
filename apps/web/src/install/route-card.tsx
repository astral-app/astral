import { sideloadTools } from 'virtual:astral-sideload-tools';
import { For, Show } from 'solid-js';

import { ExternalIcon } from '~/ui/icons';

import {
	type RouteLink,
	type RouteStep,
	type SideloadRoute,
	type Tool,
	TOOL_NAMES,
} from './sideload-routes';
import { sourceApps } from './install-links';

type StepProps = { step: RouteStep };
type OutsideLinkProps = { link: RouteLink };
type RouteCardProps = { route: SideloadRoute };

function toolLabel(tool: Tool): string {
	const version = sideloadTools[tool];

	return version ? `${TOOL_NAMES[tool]} ${version}` : TOOL_NAMES[tool];
}

/** A link that leaves the site, marked as one. */
function OutsideLink(props: OutsideLinkProps) {
	return (
		<a class='route-link' href={props.link.href}>
			<span>{props.link.label}</span>
			<ExternalIcon />
		</a>
	);
}

/** One step: what to do, then the pages it needs and the button that adds astral's source. */
function Step(props: StepProps) {
	const manager = () => props.step.source && sourceApps[props.step.source];

	return (
		<li>
			<h4>{props.step.title}</h4>
			<p>{props.step.body}</p>
			<Show when={props.step.links ?? manager()}>
				<div class='route-links'>
					<For each={props.step.links ?? []}>{(link) => <OutsideLink link={link} />}</For>
					<Show when={manager()}>
						{(app) => (
							<a
								class='pkg-dl'
								href={app().href}
								data-variant='secondary'
								data-size='sm'
							>
								<img class='pkg-app-icon' src={app().icon} alt='' />
								<span>Add to {app().name}</span>
							</a>
						)}
					</Show>
				</div>
			</Show>
		</li>
	);
}

/**
 * One way to install: its steps, then what its errors mean.
 * @param props The route to show.
 * @returns The card.
 */
export function RouteCard(props: RouteCardProps) {
	return (
		<div class='route' aria-live='polite'>
			<div class='route-head'>
				<div class='plat-head'>
					<h3>{props.route.title}</h3>
					<Show when={props.route.tool}>
						{(tool) => <span class='plat-tag'>{toolLabel(tool())}</span>}
					</Show>
				</div>
				<p>{props.route.detail}</p>
			</div>
			<ol class='route-steps'>
				<For each={props.route.steps}>{(step) => <Step step={step} />}</For>
			</ol>
			<Show when={props.route.errors.length > 0}>
				<div class='route-errors'>
					<h4>If you see an error</h4>
					<dl>
						<For each={props.route.errors}>
							{(error) => (
								<div>
									<dt>{error.shown}</dt>
									<dd>
										{error.meaning}
										<Show when={error.link}>
											{(link) => (
												<>
													{' '}
													<OutsideLink link={link()} />
												</>
											)}
										</Show>
									</dd>
								</div>
							)}
						</For>
					</dl>
				</div>
			</Show>
		</div>
	);
}
