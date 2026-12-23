astral.settings.switch("strict", "Strict", false)
astral.events.on(astral.Event.Gateway, fn(event)
	if event.type ~= "MESSAGE_CREATE" then return end
	local content = event.data.content or ""
	if astral.settings.get("strict") and content:find("spoiler", 1, true) then
		error("strict spoiler")
	end
end)
