local MANAGE_MESSAGES = 1 << 13
phone.change_channel({
	rate_limit_per_user = 4,
	permission_overwrites = { { id = phone.me(), type = 1, allow = tostring(MANAGE_MESSAGES), deny = "0" } },
})
assert(phone.send("first"):wait().status == 200, "the first send goes straight out")

local second = phone.send("second")
local second_held = second:held()
local third = phone.send("third")
assert(second_held and third:held(), "sends during slowmode are held, also for someone who manages messages")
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

phone.change_channel({ rate_limit_per_user = 2 })
assert(phone.send("before the tunnel"):wait().status == 200)
local lost = phone.send("in the tunnel")
assert(lost:held())
phone.network("offline")
phone.wait("the send to fail", || -> not lost:held())
phone.network("online")
assert(phone.send("after the tunnel"):wait().status == 200, "a send that failed does not hold the channel")
