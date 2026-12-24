local channel = phone.channel()

local fn waiting()
	return phone.shows("Cancel")
end

local fn slowmode(seconds)
	local changed = phone.request("PATCH", $"/channels/{channel}", { rate_limit_per_user = seconds }):wait()
	assert(changed.status == 200, "the channel's slowmode changes")
end

slowmode(2)
phone.view_as({})
assert(phone.send("first"):wait().status == 200, "the first send goes straight out")

local second, third = phone.send("second"), phone.send("third")
assert(second:held() and third:held(), "sends during slowmode are held")
assert(waiting(), "a toast counts down")
assert(phone.sent().content == "first", "nothing reaches Discord while it is held")

local answer = second:wait()
assert(answer.status == 200 and phone.sent().content == "second", "the held send goes out when slowmode ends")
assert(third:held(), "the next one waits a full cooldown")

phone.press("Cancel")
local cancelled = third:wait()
assert(cancelled.status == 429 and cancelled.body.code == 20016, "cancel fails the held send")
assert(phone.sent().content == "second", "a cancelled send never goes out")

phone.view_as()
slowmode(0)
assert(phone.send("free"):wait().status == 200, "channels without slowmode never wait")
