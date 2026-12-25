phone.change_channel({ rate_limit_per_user = 2 })
assert(phone.send("first"):wait().status == 200, "the first send goes straight out")

local second, third = phone.send("second"), phone.send("third")
assert(second:held() and third:held(), "sends during slowmode are held")
assert(phone.shows("Cancel"), "a toast counts down")
assert(phone.sent().content == "first", "nothing reaches Discord while it is held")

local answer = second:wait()
assert(answer.status == 200 and phone.sent().content == "second", "the held send goes out when slowmode ends")
assert(third:held(), "the next one waits a full cooldown")

phone.press("Cancel")
local cancelled = third:wait()
assert(cancelled.status == 429 and cancelled.body.code == 20016, "cancel fails the held send")
assert(phone.sent().content == "second", "a cancelled send never goes out")

phone.change_channel({ rate_limit_per_user = 0 })
assert(phone.send("free"):wait().status == 200, "channels without slowmode never wait")

local MANAGE_MESSAGES, BYPASS_SLOWMODE = 1 << 13, 1 << 52

local fn allow_me(permission)
	phone.change_channel({
		rate_limit_per_user = 3600,
		permission_overwrites = { { id = phone.me(), type = 1, allow = tostring(permission), deny = "0" } },
	})
end

allow_me(MANAGE_MESSAGES)
phone.send("start the cooldown")
local moderating = phone.send("managing messages is not enough")
assert(moderating:held(), "managing messages no longer skips slowmode")
phone.press("Cancel")
moderating:wait()

allow_me(BYPASS_SLOWMODE)
assert(phone.send("skips the wait"):wait().status == 200, "the bypass permission skips slowmode")
assert(phone.send("again"):wait().status == 200, "and keeps skipping it")
