local t = astral.i18n.t

local section = astral.settings.section(t("SECTION"))

local BUTTONS = {
	{ key = "hideApps", title = "PLUS", icon = "PlusLargeIcon", ids = { "composer.attachments" } },
	{ key = "hideGift", title = "GIFT", icon = "GiftIcon", ids = { "composer.gift" } },
	{
		key = "hideEmoji",
		title = "EMOJI",
		icon = "ChatSmileIcon",
		ids = { "composer.expressions", "composer.emoji" },
		label = "Open emoji picker",
	},
	{ key = "hideVoice", title = "VOICE", icon = "MicrophoneIcon", ids = { "Record Voice Message" } },
}

for _, button in ipairs(BUTTONS) do
	section:switch(button.key, t(button.title), false, { icon = button.icon })
	for _index, id in ipairs(button.ids) do
		astral.ui.patch({ id = id }, fn(node)
			if node.id == id and astral.settings.get(button.key, false) then
				return { hidden = true }
			end
		end)
	end
	if button.label then
		astral.ui.patch({ label = button.label }, fn()
			if astral.settings.get(button.key, false) then
				return { hidden = true }
			end
		end)
	end
end

section:switch("alwaysShowSend", t("ALWAYS_SHOW_SEND"), false, {
	icon = "SendMessageIcon",
	subtitle = t("ALWAYS_SHOW_SEND_SUBTITLE"),
})

astral.ui.insert({ id = "composer.expressions", path = "^^^" }, fn()
	if not astral.settings.get("alwaysShowSend", false) or not astral.ui.can_send_staged() then
		return nil
	end
	return {
		type = astral.InsertNodeType.View,
		width = 36,
		height = 36,
		fixed = true,
		row = true,
		justify = astral.Justify.Center,
		align = astral.Align.Center,
		label = t("SEND_UNAVAILABLE"),
		children = {
			{
				type = astral.InsertNodeType.Image,
				icon = "res://ic_mana_send_message",
				width = 20,
				height = 20,
				color = 0xFF80848E,
			},
		},
	}
end)

local MAX_PLACEHOLDER_BYTES = 255
local placeholder = astral.settings.section(t("PLACEHOLDER_SECTION"))
placeholder:text("placeholder", t("PLACEHOLDER"), "", {
	subtitle = t("PLACEHOLDER_SUBTITLE"),
	max_length = MAX_PLACEHOLDER_BYTES,
})

astral.ui.relabel(astral.Target.ComposerPlaceholder, fn()
	local text = astral.settings.get("placeholder", ""):match("^%s*(.-)%s*$")
	if text ~= "" and #text <= MAX_PLACEHOLDER_BYTES then
		return text
	end
end)
