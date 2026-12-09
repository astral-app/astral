import type { JSX } from "@solidjs/web";
import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogDescription, DialogTitle, DialogTrigger } from "@ui-sdk/solid/dialog";
import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "@ui-sdk/solid/menu";
import { createSignal } from "solid-js";
import { DotsIcon, DownloadIcon, GridIcon, PaletteIcon, PlugIcon, SearchIcon, SmileIcon } from "~/ui/icons";
import { Button, Chips, Segmented, Spinner, Switch, Tabs, TabsList, TabsPanel, TabsTab, TextField, toast, Tooltip } from "~/ui";

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

function Tile(props: { label: string; wide?: boolean; children: JSX.Element }) {
	return (
		<section class="tile" data-wide={props.wide ? "" : undefined}>
			<p class="tile-label">{props.label}</p>
			{props.children}
		</section>
	);
}

export function Buttons() {
	return (
		<Tile label="Button" wide>
			<div class="row">
				<Button>
					<DownloadIcon />
					<span>Install</span>
				</Button>
				<Button variant="secondary">Browse addons</Button>
				<Button variant="ghost">Cancel</Button>
				<Button variant="danger">Remove</Button>
				<Tooltip label="More" aria-label="More" data-variant="icon">
					<DotsIcon />
				</Tooltip>
			</div>
			<div class="row">
				<Button size="sm">Small</Button>
				<Button size="lg">Large</Button>
				<Button variant="secondary" onClick={() => wait(1500)} pendingAnnouncement="Saving">
					<Spinner />
					<span>Save (pending)</span>
				</Button>
				<Button disabled>Disabled</Button>
			</div>
		</Tile>
	);
}

export function Choices() {
	const [platform, setPlatform] = createSignal<string | null>("ios");
	return (
		<Tile label="Segmented control and chips">
			<div class="stack">
				<Segmented
					aria-label="Your phone"
					value={platform()}
					onValueChange={setPlatform}
					options={[
						{ value: "ios", label: "iOS" },
						{ value: "android", label: "Android" },
					]}
				/>
				<p class="note">Selected: {platform() ?? "none"}</p>
				<Chips
					aria-label="Addon types"
					defaultValue={["plugins"]}
					options={[
						{ value: "plugins", label: "Plugins", icon: () => <PlugIcon /> },
						{ value: "themes", label: "Themes", icon: () => <PaletteIcon /> },
						{ value: "emoji", label: "Emoji packs", icon: () => <SmileIcon /> },
						{ value: "icons", label: "Icon packs", icon: () => <GridIcon /> },
					]}
				/>
			</div>
		</Tile>
	);
}

export function TabsTile() {
	return (
		<Tile label="Tabs">
			<Tabs defaultValue="overview">
				<TabsList aria-label="Addon">
					<TabsTab value="overview">Overview</TabsTab>
					<TabsTab value="changelog">Changelog</TabsTab>
					<TabsTab value="permissions">Permissions</TabsTab>
				</TabsList>
				<TabsPanel value="overview">Shows when someone is typing, right in the channel list.</TabsPanel>
				<TabsPanel value="changelog">0.4.1: fixes the indicator on recycled rows.</TabsPanel>
				<TabsPanel value="permissions">Reads typing events. Nothing leaves your phone.</TabsPanel>
			</Tabs>
		</Tile>
	);
}

export function Settings() {
	return (
		<Tile label="Switch">
			<div class="stack">
				<Switch label="Auto-update addons" description="Checks once a day" defaultChecked />
				<Switch label="Developer mode" description="Shows the Lua console" />
				<Switch label="Locked by your admin" disabled />
			</div>
		</Tile>
	);
}

export function Fields() {
	return (
		<Tile label="Text field">
			<div class="stack">
				<TextField label="Search addons" placeholder="typing indicators" icon={() => <SearchIcon />} clearable />
				<TextField
					label="Repository URL"
					defaultValue="github.com/astral"
					description="A public git repository with a manifest.toml"
					error="That repository has no manifest.toml"
					invalid
				/>
			</div>
		</Tile>
	);
}

export function Overlays() {
	return (
		<Tile label="Menu, dialog and toast" wide>
			<div class="row">
				<Menu onAction={(value) => toast(`Chose ${String(value)}`)}>
					<MenuTrigger data-variant="secondary">
						<span>Addon actions</span>
					</MenuTrigger>
					<MenuContent sideOffset={8}>
						<MenuItem value="Update">Update</MenuItem>
						<MenuItem value="Share">Share link</MenuItem>
						<MenuSeparator />
						<MenuItem value="Remove">Remove</MenuItem>
					</MenuContent>
				</Menu>
				<Dialog>
					<DialogTrigger data-variant="secondary">
						<span>Remove addon</span>
					</DialogTrigger>
					<DialogBackdrop />
					<DialogContent>
						<DialogTitle>Remove Typing Indicators?</DialogTitle>
						<DialogDescription>Its settings go with it. You can install it again from the catalog.</DialogDescription>
						<div class="row end">
							<DialogClose data-variant="ghost">Keep it</DialogClose>
							<DialogClose data-variant="danger" onClick={() => toast.success("Addon removed")}>
								Remove
							</DialogClose>
						</div>
					</DialogContent>
				</Dialog>
				<Button
					onClick={() =>
						toast("Theme applied", {
							description: "Midnight Bloom is now active",
							action: { label: "Undo", onAction: () => toast("Back to Default") },
						})
					}
				>
					Show a toast
				</Button>
			</div>
		</Tile>
	);
}
