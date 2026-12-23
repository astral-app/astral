astral.events.on(astral.Event.Gateway, fn(event)
	if event.type ~= "MESSAGE_CREATE" and event.type ~= "MESSAGE_UPDATE" then return end
	local content = event.data.content or ""
	local author = event.data.author
	if author and author.id and #content > 10 and content:find("hello", 1, true) then
		astral.state.last = author.id
	end
end)
