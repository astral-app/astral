import { For, Show } from 'solid-js';

import type { Session } from '~/studio/session';
import { addonId } from '~/studio/workspace/addon-files';
import {
	DEFAULT_DESCRIPTION,
	FIRST_VERSION,
	listedIn,
	withDetail,
} from '~/studio/workspace/plugin-details';

import { PLUGIN_ICONS } from './plugin-icons';

type PluginFieldsProps = { session: Session; title: string };
type Field = { key: string; label: string; hint: () => string; list?: boolean };

/**
 * What a plugin's manifest says that its code doesn't tell: version, description, ID, icon, websites and synced storage.
 * @param props The session holding the open plugin, and its name.
 * @returns The fields.
 */
export function PluginFields(props: PluginFieldsProps) {
	const fields: Field[] = [
		{ key: 'version', label: 'Version', hint: () => FIRST_VERSION },
		{ key: 'description', label: 'Description', hint: () => DEFAULT_DESCRIPTION },
		{ key: 'id', label: 'ID', hint: () => addonId('plugin', props.title) },
		{
			key: 'network_hosts',
			label: 'Websites',
			hint: () => 'api.example.com, *.example.org',
			list: true,
		},
		{
			key: 'synced_storage',
			label: 'Synced data',
			hint: () => 'Storage keys to sync between devices',
			list: true,
		},
	];
	const details = () => props.session.details;
	const text = (key: string) => {
		const value = details()[key];

		return Array.isArray(value) ? value.join(', ') : String(value ?? '');
	};
	const icon = () => text('icon');
	const icons = () => [...new Set([...Object.keys(PLUGIN_ICONS), icon()])].filter(Boolean);

	function set(key: string, value: string | string[]) {
		props.session.details = withDetail(details(), key, value);
	}

	return (
		<>
			<For each={fields}>
				{(field) => (
					<label class='pg-field'>
						<span class='pg-field-label'>{field.label}</span>
						<input
							class='pg-input'
							value={text(field.key)}
							placeholder={field.hint()}
							spellcheck={field.key === 'description'}
							onChange={({ currentTarget: { value } }) =>
								set(field.key, field.list ? listedIn(value) : value.trim())
							}
						/>
					</label>
				)}
			</For>
			<label class='pg-field'>
				<span class='pg-field-label'>Icon</span>
				<span class='pg-icon-field'>
					<Show when={PLUGIN_ICONS[icon()]}>
						{(url) => <img class='pg-icon-picture' src={url()} alt='' />}
					</Show>
					<select
						class='pg-input'
						value={icon()}
						onChange={(event) => set('icon', event.currentTarget.value)}
					>
						<option value=''>None</option>
						<For each={icons()}>{(name) => <option value={name}>{name}</option>}</For>
					</select>
				</span>
			</label>
		</>
	);
}
