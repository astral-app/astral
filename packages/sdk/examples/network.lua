local address = astral.net.url("https://example.com/search", { q = "a & b" })
local request = astral.net.request({ url = address }, fn(response)
	if response.failure == astral.Failure.Offline then
		astral.log("try again later")
	end
end)
astral.net.cancel(request)

astral.net.pages({
	first = 1,
	most = 2,
	request = |page| -> { url = astral.net.url("https://example.com/list", { page = page }) },
	next = |_, page| -> page + 1,
	page = |response| -> response.ok,
})

astral.net.stream({ url = "https://example.com/events" }, fn(message)
	astral.log(message.event or "the stream ended")
end)

local socket
socket = astral.net.socket("wss://example.com/live", fn(event)
	if event.event == "open" then
		astral.net.send(socket, "hello")
		astral.net.close(socket)
	end
end)
