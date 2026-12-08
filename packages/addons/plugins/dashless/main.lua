local t = astral.i18n.t

astral.settings.switch("enabled", t("ENABLED"), true, { subtitle = t("ENABLED_SUBTITLE") })

local function replace_dashes(text)
	if type(text) ~= "string" or not text:find("-", 1, true) then
		return nil
	end
	return (text:gsub("-", " "))
end

astral.ui.relabel(astral.Target.ChannelName, function(node)
	if not astral.settings.get("enabled", true) or type(node) ~= "table" then
		return nil
	end
	return replace_dashes(node.text)
end)

astral.ui.relabel(astral.Target.ComposerPlaceholder, function(node)
	if not astral.settings.get("enabled", true) or type(node) ~= "table" then
		return nil
	end
	local text = node.text
	if type(text) ~= "string" or not text:find("#", 1, true) then
		return nil
	end
	return replace_dashes(text)
end)
