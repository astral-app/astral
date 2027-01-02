local INPUT_ROW = { id = "composer", path = "^^^" }
local BACK_BUTTON = "nav.back"
local PROFILE_BUTTON = "you_bar_profile_button"
local STATUS_BUBBLE = "you.status_large_circle"
local NAME_AFTER_BUBBLE = 2
local AVATAR_SIZE = 32
local AVATAR_PIXELS = 96
local AVATAR_GAP = 8
local DECORATION_SIZE = 38
local DECORATION_URL = "https://cdn.discordapp.com/avatar-decoration-presets/"
local STATUS_SIZE = 10
local STATUS_BORDER = 2
local SCREEN_SETTLE_MS = 600
local NEXT_SHEET_WITHIN_MS = 600
local PICKER_WAIT_MS = 3000
local MAX_BACK_PRESSES = 4
local STREAMING_ACTIVITY = 1
local STATUS_ICONS = {
	online = "res://rn_status_online",
	idle = "res://rn_status_idle",
	dnd = "res://rn_status_dnd",
	streaming = "res://rn_status_streaming",
	offline = "res://rn_status_offline",
	invisible = "res://rn_status_offline",
}
local t = astral.i18n.t
local values = astral.settings.values

local ACTIONS = {
	astral.settings.option("profile", t("OPEN_PROFILE")),
	astral.settings.option("status", t("OPEN_STATUS_PICKER")),
}

astral.settings.choice("press", t("PRESS"), ACTIONS, "profile")
astral.settings.choice("longPress", t("LONG_PRESS"), ACTIONS, "status")
astral.settings.switch("status", t("SHOW_STATUS"), false, { subtitle = t("SHOW_STATUS_SUBTITLE") })
astral.settings.switch("collapse", t("COLLAPSE"), false, { subtitle = t("COLLAPSE_SUBTITLE") })

local status, picker
local typing = false

local fn centered(size)
	return (AVATAR_SIZE - size) / 2
end

local fn picture(url, size, offset)
	return {
		type = astral.InsertNodeType.Image,
		icon = url,
		width = size,
		height = size,
		absolute = true,
		margin = { offset, offset, 0, 0 },
	}
end

local fn status_badge()
	local size = STATUS_SIZE + 2 * STATUS_BORDER
	local offset = AVATAR_SIZE - size + STATUS_BORDER
	return {
		type = astral.InsertNodeType.View,
		width = size,
		height = size,
		radius = size / 2,
		absolute = true,
		margin = { offset, offset, 0, 0 },
		padding = STATUS_BORDER,
		background = "surface",
		children = {
			{ type = astral.InsertNodeType.Image, icon = STATUS_ICONS[status], width = STATUS_SIZE, height = STATUS_SIZE },
		},
	}
end

local fn avatar(node)
	-- "composer" also starts the ids of the buttons in the chat input.
	if node.key != "" or (typing and values.collapse == true) then
		return nil
	end
	local id = astral.discord.me()
	local me = id and astral.discord.user(id)
	if not me then
		return nil
	end
	local channel = astral.ui.composer_channel()
	local guild = channel and astral.discord.channel_guild(channel)
	local face = picture(astral.discord.avatar_url(me, { size = AVATAR_PIXELS, guild = guild }), AVATAR_SIZE, 0)
	face.radius = AVATAR_SIZE / 2
	face.cover = true
	local children = { face }
	local decoration = me.avatar_decoration_data?.asset
	if decoration then
		children[#children + 1] = picture($"{DECORATION_URL}{decoration}.png?size={AVATAR_PIXELS}", DECORATION_SIZE, centered(DECORATION_SIZE))
	end
	if values.status == true and STATUS_ICONS[status] then
		children[#children + 1] = status_badge()
	end
	return {
		type = astral.InsertNodeType.View,
		position = astral.InsertPosition.Start,
		width = AVATAR_SIZE,
		height = AVATAR_SIZE,
		fixed = true,
		margin = { 0, 0, AVATAR_GAP, 0 },
		action = "press",
		long_action = "longPress",
		label = t("YOUR_AVATAR"),
		children = children,
	}
end

local fn return_to_chat(opening)
	if picker != opening or opening.node then
		return
	end
	picker = nil
	if opening.channel then
		astral.ui.open_channel(opening.channel)
	end
end

-- A press on a screen that is still sliding in does nothing.
local fn press_when_settled(control, options)
	astral.sleep(SCREEN_SETTLE_MS)
	astral.ui.press(control, options)
end

local fn leave_chat()
	for _ = 1, MAX_BACK_PRESSES do
		local channel = astral.ui.composer_channel()
		if not channel then
			return
		end
		astral.ui.press(BACK_BUTTON)
		-- The chat input stays in the background on some versions of Discord, so this may only pass the time.
		astral.ui.wait_for(|| -> astral.ui.composer_channel() != channel, { within = SCREEN_SETTLE_MS })
	end
end

local fn open_picker(opening)
	leave_chat()
	press_when_settled(PROFILE_BUTTON)
	opening.pressed = true
	press_when_settled(STATUS_BUBBLE, { after = NAME_AFTER_BUBBLE })
	if not astral.ui.wait_for(|| -> opening.shown, { within = PICKER_WAIT_MS }) then
		return_to_chat(opening)
	end
end

local actions = {
	profile = fn()
		local id = astral.discord.me()
		if id then
			astral.ui.open($"discord://-/users/{id}")
		end
	end,
	-- Discord opens its status picker only from the You screen, so the chat comes back once it closes.
	status = fn()
		if not picker then
			picker = { channel = astral.ui.composer_channel() }
			astral.async(open_picker, picker)
		end
	end,
}

astral.ui.insert(INPUT_ROW, avatar, fn(_node, gesture)
	local action = actions[values[gesture]]
	if action then
		action()
	end
end)

astral.events.on(astral.Event.SheetChange, fn(sheet)
	local opening = picker
	if not opening?.pressed then
		return
	end
	if sheet.state == "open" then
		opening.node = sheet.node
		opening.shown = true
	elseif sheet.node == opening.node then
		opening.node = nil
		-- "Set a custom status" closes the picker and opens its own sheet.
		astral.time.after(NEXT_SHEET_WITHIN_MS, || -> return_to_chat(opening))
	end
end)

astral.events.on(astral.Event.ComposerChange, fn(change)
	local now_typing = change.text != ""
	if now_typing != typing then
		typing = now_typing
		if values.collapse == true then
			astral.ui.refresh()
		end
	end
end)

local fn status_of(session)
	for _, activity in ipairs(type(session.activities) == "table" and session.activities or {}) do
		if type(activity) == "table" and activity.type == STREAMING_ACTIVITY then
			return "streaming"
		end
	end
	return session.status
end

local fn remember_status(sessions)
	local chosen
	for _, session in ipairs(type(sessions) == "table" and sessions or {}) do
		if type(session) == "table" and (chosen == nil or session.session_id == "all") then
			chosen = session
		end
	end
	local new_status = chosen and status_of(chosen)
	if new_status and new_status != status then
		status = new_status
		astral.ui.refresh()
	end
end

astral.events.on(astral.Event.Gateway, fn(event)
	if event.type == astral.DispatchType.Ready then
		picker = nil
		remember_status(event.data?.sessions)
	else
		remember_status(event.data)
	end
end, { astral.DispatchType.Ready, astral.DispatchType.SessionsReplace })
