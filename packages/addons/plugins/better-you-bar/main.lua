local BAR = "you-bar-card"
local BELL = "you_bar_notifications_button"
-- Everything added to one row goes to the same end of it, so the button after the bell sits in the row around.
local BUTTON_ROW = "^"
local BAR_ROW = "^^"
local BAR_ROW_MARGIN = { 0, 14, 12, 0 }
local BUTTON_SIZE = 32
local ICON_SIZE = 18
local BAR_RADIUS = 16
-- iOS sends no touches to a view that is fully transparent.
local HIDDEN_OPACITY = 0.011
-- Discord's own bar shows through the picture, so the name and buttons stay readable in every theme.
local PICTURE_OPACITY = 0.35
local SHEET_SETTLE_MS = 500
local MOST_CHANNELS = 200
local MOST_SERVERS = 255
local TEXT_CHANNEL = 0
-- Discord sets this flag on the channels of a server that you cannot see.
local HIDDEN_CHANNEL = 1 << 17
local FAVORITES = "favorites"

local NAMEPLATE = "nameplate"
local PICTURE = "image"
local NO_BACKGROUND = "none"

local t = astral.i18n.t
local settings = astral.settings.values

local fn star_targets()
	local targets = { astral.settings.option(FAVORITES, t("FAVORITES")) }
	for _, guild in ipairs(astral.discord.guilds()) do
		if #targets > MOST_SERVERS then
			break
		end
		targets[#targets + 1] = astral.settings.option(guild.id, guild.name)
	end
	return targets
end

local buttons = astral.settings.section(t("SECTION_BUTTONS"))
buttons:switch("showDirectMessages", t("SHOW_DIRECT_MESSAGES"), false, t("SHOW_DIRECT_MESSAGES_SUBTITLE"))
buttons:switch("showFavorites", t("SHOW_FAVORITES"), true, t("SHOW_FAVORITES_SUBTITLE"))
buttons:choice("starTarget", t("STAR_TARGET"), star_targets(), FAVORITES, { subtitle = t("STAR_TARGET_SUBTITLE"), searchable = true })
buttons:switch("hideNotifications", t("HIDE_NOTIFICATIONS"), false, t("HIDE_NOTIFICATIONS_SUBTITLE"))
buttons:switch("showSettings", t("SHOW_SETTINGS"), true, t("SHOW_SETTINGS_SUBTITLE"))

local background = astral.settings.section(t("SECTION_BACKGROUND"))
background:choice("background", t("BACKGROUND"), {
	astral.settings.option(NAMEPLATE, t("BACKGROUND_NAMEPLATE"), t("BACKGROUND_NAMEPLATE_SUBTITLE")),
	astral.settings.option(PICTURE, t("BACKGROUND_IMAGE"), t("BACKGROUND_IMAGE_SUBTITLE")),
	astral.settings.option(NO_BACKGROUND, t("BACKGROUND_NONE"), t("BACKGROUND_NONE_SUBTITLE")),
}, NAMEPLATE)
background:text("backgroundImage", t("IMAGE_URL"), "", t("IMAGE_URL_SUBTITLE"))

local fn star_server()
	local target = settings.starTarget
	return target and target != FAVORITES and astral.discord.guild(target) or nil
end

local fn first_channel(guild_id)
	local first
	for _, row in ipairs(astral.discord.stored_scan("channels", guild_id, MOST_CHANNELS)) do
		local channel = row.value
		local readable = channel.type == TEXT_CHANNEL and (channel.flags or 0) & HIDDEN_CHANNEL == 0
		if readable and (not first or channel.position < first.position) then
			first = channel
		end
	end
	return first?.id
end

-- A server inside a closed folder has no button to press, so one of its channels opens instead.
local fn open_server(guild_id)
	if astral.ui.press($"navigation.server:{guild_id}") then
		return
	end
	local channel_id = first_channel(guild_id)
	if channel_id then
		astral.ui.open_channel(channel_id)
	end
end

local SHORTCUTS = {
	messages = {
		setting = "showDirectMessages",
		icon = "res://ic_mana_chat",
		label = || -> t("DIRECT_MESSAGES"),
		press = || -> astral.ui.press("navigation.messages"),
	},
	favorites = {
		setting = "showFavorites",
		icon = "res://ic_mana_star",
		label = || -> star_server()?.name or t("FAVORITES"),
		press = fn()
			local server = star_server()
			if server then
				open_server(server.id)
			else
				astral.ui.press("navigation.messages", { after = 1, label = t("FAVORITES"), string = "FAVORITES" })
			end
		end,
	},
	settings = {
		setting = "showSettings",
		icon = "res://ic_mana_settings",
		label = || -> t("SETTINGS"),
		press = fn()
			astral.ui.press("you_bar_profile_button")
			astral.time.after(SHEET_SETTLE_MS, || -> astral.ui.press("you_tab_settings_button"))
		end,
	},
}

local fn add_shortcut(action, path, position, margin)
	local shortcut = SHORTCUTS[action]
	astral.ui.insert({ id = BELL, path = path }, fn()
		if not settings[shortcut.setting] then
			return nil
		end
		-- Discord draws a box behind the bell only under a gradient theme.
		local box = astral.ui.app_background() and "surface" or nil
		return {
			type = astral.InsertNodeType.View,
			position = position,
			width = BUTTON_SIZE,
			height = BUTTON_SIZE,
			margin = margin,
			fixed = true,
			radius = box,
			background = box,
			justify = astral.Justify.Center,
			align = astral.Align.Center,
			action = action,
			label = shortcut.label(),
			children = {
				{
					type = astral.InsertNodeType.Image,
					icon = shortcut.icon,
					width = ICON_SIZE,
					height = ICON_SIZE,
					color = "text",
				},
			},
		}
	end, fn(_node, pressed)
		if pressed == action then
			shortcut.press()
		end
	end)
end

add_shortcut("messages", BUTTON_ROW, astral.InsertPosition.Start)
add_shortcut("favorites", BUTTON_ROW, astral.InsertPosition.Start)
add_shortcut("settings", BAR_ROW, astral.InsertPosition.End, BAR_ROW_MARGIN)

astral.ui.patch({ id = BELL }, fn()
	return settings.hideNotifications and { opacity = HIDDEN_OPACITY } or nil
end)

local fn background_image()
	if settings.background != PICTURE then
		return nil
	end
	return tostring(settings.backgroundImage or ""):match("^%s*(https://%S+)%s*$")
end

-- The nameplate is the layer Discord draws right after the bar's own background.
astral.ui.patch({ id = BAR, path = "+" }, fn()
	local covered = settings.background == NO_BACKGROUND or background_image() != nil
	return covered and { hidden = true } or nil
end)

astral.ui.insert({ id = BAR, path = "^" }, fn()
	local image = background_image()
	return image and {
		type = astral.InsertNodeType.Native,
		kind = "view",
		absolute = true,
		fill = true,
		fill_height = true,
		props = { opacity = PICTURE_OPACITY },
		children = {
			{
				type = astral.InsertNodeType.Image,
				icon = image,
				cover = true,
				animated = true,
				fill = true,
				fill_height = true,
				radius = BAR_RADIUS,
			},
		},
	} or nil
end)

for _, key in ipairs({ "showDirectMessages", "showFavorites", "starTarget", "hideNotifications", "showSettings", "background", "backgroundImage" }) do
	astral.settings.on_change(key, || -> astral.ui.refresh())
end
