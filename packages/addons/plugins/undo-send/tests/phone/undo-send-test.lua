phone.set("seconds", 2)

local sent = phone.send("hello")
assert(sent:held(), "holds a send")
assert(phone.shows("Sending in 2 s"), "counts from the setting")
phone.wait("the countdown", || -> phone.shows("Sending in 1 s"))
assert(sent:answer() == nil, "still held at the last second")
assert(sent:wait().status == 200 and phone.sent().content == "hello", "sends when the count ends")

local fn composer()
	return phone.eval("return astral.ui.composer_text()")
end

local fn undo(content)
	local undone = phone.send(content)
	assert(undone:held(), "holds the next send")
	phone.press("Undo")
	undone:wait()
	assert(phone.sent().content == "hello", "an undone send never goes out")
end

undo("oops")
assert(composer() == "oops", "the text goes back into the chat input")

undo("first")
assert(composer() == "first\noops", "newer text in the chat input is kept")

local long = string.rep("猫", 1900)
undo(long)
assert(composer():sub(1, #long) == long, "a long message in any script comes back whole")

phone.eval("astral.ui.insert_text('', { replace = true })")
local home, other = phone.channel(), nil
for _, channel in ipairs(phone.channels()) do
	if channel.writable and channel.id != home then
		other = channel.id
	end
end
local elsewhere = phone.send("for the first chat")
assert(elsewhere:held(), "holds a send from a chat that is left")
phone.eval($"astral.ui.open_channel('{other}')")
phone.wait("the other chat", || -> phone.channel() == other)
phone.press("Undo")
elsewhere:wait()
assert(phone.channel() == home, "Undo goes back to the chat the message was for")
assert(composer() == "for the first chat", "and puts the text there")
assert(phone.sent().content == "hello", "without sending it")
