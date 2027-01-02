local friend = phone.friend()

local fn arrives(content, reply)
	local message = phone.hears(content, { reply = reply })
	return phone.received(message.id) != nil, message.id
end

phone.set("keywords", "spoiler\nfree nitro\nпривет")
assert(not arrives("A SPOILER ahead"), "a hidden word hides the message")
assert(not arrives("join free nitro now"), "a hidden phrase hides the message")
assert(not arrives("ПРИВЕТ всем"), "capitals do not matter in any alphabet")
assert(arrives("ordinary message"), "ordinary messages arrive")

phone.act({ kind = "tie", user = friend, tie = "blocked" })
assert(not arrives("hello"), "blocked people are hidden")

local loaded = phone.request("GET", $"/channels/{phone.channel()}/messages?limit=50"):wait()
assert(loaded.status == 200 and #loaded.body > 0, "history still loads")
for _, message in ipairs(loaded.body) do
	assert(message.author.id != friend, "loaded history leaves blocked people out")
	assert(not message.content:lower():find("spoiler", 1, true), "loaded history leaves hidden words out")
end

local own = phone.send("my own spoiler"):wait()
assert(own.status == 200 and phone.received(own.body.id), "your own messages stay")

phone.set("blocked", false)
assert(arrives("hello again"), "the setting shows blocked people again")

phone.set("users", friend)
assert(not arrives("and again"), "people on the list are hidden")

phone.set("users", "")
phone.set("unhoistedMessages", true)
local marlow <const> = "1300000000010000102"
local sol <const> = "1300000000020000103"

local fn arrives_from(user)
	return phone.received(phone.hears("hello from me", { user = user }).id) != nil
end

assert(arrives_from(marlow), "people with a hoisted role stay")
assert(not arrives_from(sol), "people without a hoisted role are hidden")
assert(phone.received(phone.send("mine stays"):wait().body.id), "your own messages stay without a role")

phone.set("unhoistedMessages", false)
assert(arrives_from(sol), "the setting shows them again")
