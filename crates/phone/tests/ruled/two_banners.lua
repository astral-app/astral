local banners = {}
local place
astral.events.on(astral.Event.Gateway, fn(event)
	if event.type == "MESSAGE_CREATE" then
		banners[#banners + 1] = { type = "text", text = "Someone wrote" }
		astral.ui.refresh()
	end
end)
astral.ui.insert({ id = "message.content:" }, fn(node)
	place = place or node.key
	if node.key == place and #banners > 0 then
		return { type = "view", children = banners }
	end
end)
