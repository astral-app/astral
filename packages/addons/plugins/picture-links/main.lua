local t = astral.i18n.t

local AVATAR = "Avatar"
local BANNER = "profile-banner-color"
local AVATAR_SIZE = 80
local AVATAR_LEFT = 16
local AVATAR_OVER_BANNER = 40
local IN_VIEWER = "[?&]size=1024%f[%D]"
local LONGEST_SOURCE = 88
local FULL_SIZE = 4096
local OPENS_WITHIN_MS = 2000
local BUTTON_BACKGROUND = 0x8F000000
local BUTTON_RADIUS = 8
local BUTTON_PADDING = 10
local ICON_SIZE = 24
local ICON_COLOR = 0xFFFBFBFB

-- What Discord's viewer shows: { url, opened_at, buttons = the node its buttons are in }.
local shown

local fn sized(url, size)
	return (url:gsub("([?&]size=)%d+", $"%1{size}"))
end

local fn picture_under(id)
	return astral.ui.media_under(id)[1]
end

-- Discord's viewer opens for the avatar only, so other pictures take the avatar's place in it.
local fn show(url)
	local avatar = picture_under(AVATAR)
	if not avatar then
		return
	end
	if shown?.patch then
		shown.patch:remove()
	end
	local full = sized(url, FULL_SIZE)
	local props = { uri = full, scale = "fit", animated = full:find("animated=true", 1, true) != nil }
	local source = astral.text.truncate(avatar:match("^[^?]+"), LONGEST_SOURCE, "")
	shown = { url = full, opened_at = astral.time.now_ms() }
	shown.patch = astral.ui.patch({ source = source }, fn(image)
		return (source .. image.key):find(IN_VIEWER) and { props = props }
	end)
end

local fn is_opening()
	return shown != nil and astral.time.now_ms() - shown.opened_at < OPENS_WITHIN_MS
end

local fn open(url)
	if is_opening() then
		return
	end
	show(url)
	if not astral.ui.press(AVATAR) then
		astral.ui.toast(t("FAILED"))
	end
end

astral.ui.on(AVATAR, "press", fn()
	local avatar = not is_opening() and picture_under(AVATAR)
	if avatar then
		show(avatar)
	end
end)

-- Half of the avatar lies over the banner, and taps there reach the banner instead.
astral.ui.insert(BANNER, fn()
	return {
		type = astral.InsertNodeType.View,
		absolute = true,
		fill = true,
		fill_height = true,
		justify = astral.Justify.End,
		action = BANNER,
		label = t("VIEW_BANNER"),
		children = {
			{
				type = astral.InsertNodeType.View,
				width = AVATAR_SIZE,
				height = AVATAR_OVER_BANNER,
				margin = { AVATAR_LEFT, 0, 0, 0 },
				action = AVATAR,
			},
		},
	}
end, fn(_node, pressed)
	local url = picture_under(pressed)
	if url then
		open(url)
	end
end)

astral.ui.on(AVATAR, "longPress", fn()
	local id = picture_under(AVATAR)?:match("/guilds/%d+/users/(%d+)/avatars/")
	local user = id and astral.discord.user(id)
	if not user?.avatar then
		return false
	end
	open(astral.discord.avatar_url(user, { size = FULL_SIZE }))
	return true
end)

local fn button(action, icon, label)
	return {
		type = astral.InsertNodeType.View,
		padding = BUTTON_PADDING,
		background = BUTTON_BACKGROUND,
		radius = BUTTON_RADIUS,
		action = action,
		label = label,
		children = {
			{ type = astral.InsertNodeType.Image, icon = icon, width = ICON_SIZE, height = ICON_SIZE, color = ICON_COLOR },
		},
	}
end

local actions = {
	share = fn(url)
		astral.ui.share(url)
	end,
	save = fn(url)
		local name = url:match("([^/?]+)%?") or "picture.webp"
		astral.ui.share_file(url, name, fn(saved)
			if not saved then
				astral.ui.toast(t("SAVE_FAILED"))
			end
		end)
	end,
}

astral.ui.insert({ id = "viewer-header", path = ">+" }, fn(node)
	if is_opening() then
		shown.buttons ??= node.node
	end
	if shown == nil or shown.buttons != node.node then
		return nil
	end
	return {
		button("share", "res://ic_mana_share", t("SHARE")),
		button("save", "res://ic_mana_download", t("SAVE")),
	}
end, fn(_node, action)
	actions[action](shown.url)
end)
