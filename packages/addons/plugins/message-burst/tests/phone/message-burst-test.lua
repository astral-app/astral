local first = phone.send("first"):wait()
assert(first.status == 200)

local second = phone.send("second", { nonce = "42" }):wait()
assert(second.status == 200 and second.body.id == first.body.id, "a quick follow-up is answered with the edited message")
assert(second.body.nonce == "42", "the answer carries the send's own nonce")
assert(phone.sent().id == first.body.id and phone.sent().content == "first\nsecond", "it joins the previous message with a new line")

local reply = phone.send("reply", { message_reference = { channel_id = phone.channel(), message_id = first.body.id } }):wait()
assert(reply.body.id != first.body.id, "replies send normally")

phone.set("space", true)
assert(phone.send("joined"):wait().body.content == "reply joined", "the setting joins with a space")

local quick, quicker = phone.send("one"), phone.send("two")
assert(quick:wait().status == 200 and quicker:wait().status == 200)
assert(phone.sent().content == "reply joined one two", "edits go out one after the other")

phone.hears("me too")
local after = phone.send("after someone else"):wait()
assert(after.body.content == "after someone else", "someone else's message breaks the burst")

phone.set("window", 1)
local pause = os.clock() + 1.2
phone.wait("the end of the burst", || -> os.clock() > pause)
assert(phone.send("late"):wait().body.content == "late", "outside the burst window it sends normally")

phone.hears("and now")
phone.set("window", 60)
phone.send(string.rep("я", 1000)):wait()
local joined = phone.send(string.rep("я", 900)):wait()
assert(utf8.len(joined.body.content) == 1901, "the limit counts letters, not bytes")
