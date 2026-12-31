local before = 0

local fn contents(count)
	local messages = phone.wait($"{count} parts", fn()
		local messages = phone.messages()
		return #messages >= before + count and messages
	end)
	local parts = {}
	for index = before + 1, #messages do
		parts[#parts + 1] = messages[index].content
	end
	return parts
end

local fn send(content, count)
	before = #phone.messages()
	local answer = phone.send(content):wait()
	return contents(count), answer
end

local limit = send(string.rep("a", 2000), 1)
assert(limit[1] == string.rep("a", 2000), "messages at the limit pass untouched")

local lines = {}
for index = 1, 60 do
	lines[index] = string.format("line %02d %s", index, string.rep("x", 40))
end
local parts, answer = send(table.concat(lines, "\n"), 2)
assert(answer.status == 200 and #parts[1] <= 2000, "the first part fits")
assert(parts[1]:sub(-9) == "xxxxxxxxx", "it splits at a new line and drops the trailing break")
assert(parts[2]:sub(1, 7) == "line 41", "the rest follows as its own message")

parts = send(string.rep("p", 1200) .. "\n\n" .. string.rep("q", 500) .. "\n" .. string.rep("r", 900), 2)
assert(parts[1] == string.rep("p", 1200), "a blank line beats a later line break")
assert(parts[2]:sub(1, 1) == "q", "the next part starts after the blank line")

local code = {}
for index = 1, 80 do
	code[index] = string.format("local value_%02d = %s", index, string.rep("1", 20))
end
parts = send("```lua\n" .. table.concat(code, "\n") .. "\n```", 2)
assert(parts[1]:sub(-4) == "\n```" and #parts[1] <= 2000, "a part that ends inside a code block closes it")
assert(parts[2]:sub(1, 7) == "```lua\n", "the next part reopens it with its language")

phone.set("mode", "characters")
parts = send(string.rep("c", 2500), 2)
assert(#parts[1] == 2000 and #parts[2] == 500, "strict mode cuts at the limit")
parts = send(string.rep("😀", 1100), 2)
assert(utf8.len(parts[1]) == 1000, "emoji count as two units")

phone.set("maxParts", 2)
local refused = phone.send(string.rep("d", 4001)):wait()
assert(refused.status == 400, "more parts than the cap are left to Discord")
phone.wait("a toast that tells how many parts it needs", function()
	return phone.shows("Message too long")
end)

phone.gateway(astral.DispatchType.UserUpdate, { id = phone.me(), username = "nova", discriminator = "0", premium_type = 2 })
assert(phone.eval("return astral.storage.get('premium_type')") == "2", "Nitro is remembered")

phone.gateway(astral.DispatchType.UserUpdate, { id = phone.me(), username = "nova", discriminator = "0", premium_type = 0 })
phone.set("maxParts", 5)
phone.set("mode", "newlines")
parts = send(string.rep("e", 9900), 5)
assert(#table.concat(parts) == 9900, "the longest message without a break is split")
parts = send(string.rep("😀 ", 3000), 5)
assert(utf8.len(parts[1]) <= 1334, "a long message of emoji is split")

before = #phone.messages()
phone.network("offline")
assert(phone.send(string.rep("f", 2500)):wait().blocked, "the first part cannot leave")
phone.network("online")
local pause = os.clock() + 1.5
phone.wait("a part that must not come", || -> os.clock() > pause)
assert(#phone.messages() == before, "nothing follows a first part that never arrived")
