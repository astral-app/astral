astral.events.on("gateway", fn(event)
	if event.type != "TYPING_START" then return end
	astral.net.request({ url = "https://api.example.com/items/" .. event.data.user_id .. "?new=1" }, fn(response)
		local data = response.status == 200 and response.json
		if not data or type(data) != "table" or not data.items or not data.items[1] then return end
		astral.log(data.items[1].name:upper())
	end)
end)
