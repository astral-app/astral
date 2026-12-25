local BYPASS_SLOWMODE = 1 << 52
phone.change_channel({
	rate_limit_per_user = 3600,
	permission_overwrites = { { id = phone.me(), type = 1, allow = tostring(BYPASS_SLOWMODE), deny = "0" } },
})

for _, content in ipairs({ "first", "second", "third" }) do
	assert(phone.send(content):wait().status == 200, "the bypass permission skips slowmode")
	assert(phone.sent().content == content)
end
