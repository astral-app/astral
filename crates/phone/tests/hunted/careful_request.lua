astral.events.on("gateway", fn(event)
	if event.type != "TYPING_START" then return end
	astral.net.request({ url = "https://api.example.com/items" }, fn(response)
		local data = response.status == 200 and response.json
		if not data or not data.items then return end
		for _, item in ipairs(data.items) do
			local name = item.name or "Nameless"
			astral.log(name .. " " .. (item.count or 0) + 1)
		end
	end)
end)
