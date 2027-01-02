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

local ROUNDED = { setting = "radius", default = DEFAULT_RADIUS }

for _, source in ipairs(AVATAR_SOURCES) do
	astral.ui.patch({ source = source }, { radius = ROUNDED })
end

astral.ui.patch({ source = GUILD_MEMBER_AVATARS }, {
	when = { { fact = astral.Fact.Key, contains = "/avatars/" } },
	radius = ROUNDED,
})
