local t = astral.i18n.t

local SCALES = { "50", "75", "125", "150" }
local STICKER_HOSTS = { "https://media.discordapp.net", "https://cdn.discordapp.com", "https://discord.com" }

local choices = {}
for _, percent in ipairs(SCALES) do
	choices[#choices + 1] = astral.settings.option(percent, $"{percent}%")
end
astral.settings.section(t("SCALE")):choice("scale", t("SCALE"), choices, "75", t("SCALE_SUBTITLE"))

for _, host in ipairs(STICKER_HOSTS) do
	astral.ui.patch({ source = $"{host}/stickers/" }, {
		size_scale = { setting = "scale", default = 75, times = 0.01 },
	})
end
