local t = astral.i18n.t

local DEFAULT_RADIUS = 8
local GUILD_MEMBER_AVATARS = "https://cdn.discordapp.com/guilds/"
local AVATAR_SOURCES = {
	"https://cdn.discordapp.com/avatars/",
	"https://cdn.discordapp.com/embed/avatars/",
	"https://media.discordapp.net/avatars/",
}

astral.settings.number("radius", t("CORNER_RADIUS"), {
	min = 0,
	max = 64,
	step = 1,
	default = DEFAULT_RADIUS,
	subtitle = t("CORNER_RADIUS_SUBTITLE"),
	section = t("AVATARS"),
})

local fn rounded()
	return { radius = tonumber(astral.settings.values.radius) or DEFAULT_RADIUS }
end

for _, source in ipairs(AVATAR_SOURCES) do
	astral.ui.patch({ source = source }, rounded)
end

astral.ui.patch({ source = GUILD_MEMBER_AVATARS }, fn(node)
	if tostring(node.key or ""):find("/avatars/", 1, true) then
		return rounded()
	end
end)

astral.settings.on_change("radius", fn()
	astral.ui.refresh()
end)
