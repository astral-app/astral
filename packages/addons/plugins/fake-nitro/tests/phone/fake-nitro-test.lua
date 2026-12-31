local EMOJI = "https://cdn.discordapp.com/emojis/900000000000000001.webp?size=48&name=party&animated=true"
local STICKER = "https://media.discordapp.net/stickers/900000000000000002.gif?size=160&name=Wave"
local EMBED_LINKS = "16384"

phone.settle()
assert(phone.send("hello"):wait().status == 200, "plain messages pass")
assert(phone.sent().content == "hello", "plain messages stay as they were")

phone.change_channel({
	permission_overwrites = {
		{ id = "1575508337838006282", type = 0, allow = "0", deny = EMBED_LINKS },
	},
})
phone.settle()
local before = #phone.messages()
local held = phone.send("hi <a:party:900000000000000001>!")
assert(held:held() and phone.shows("Links won't embed here"), "asks first where links don't embed")
phone.press("Cancel")
phone.settle()
assert(#phone.messages() == before, "cancelling sends nothing")
held = phone.send("hi <a:party:900000000000000001>!")
assert(held:held(), "asks every time")
phone.press("Send anyway")
held:wait()
assert(
	phone.sent().content == $"hi [party]({EMOJI})!",
	$"sends a hyperlink, not {phone.sent().content}"
)
local shown = phone.wait("the sent message", || -> phone.received(phone.sent().id))
assert(
	shown.content == "hi <a:party:900000000000000001>!",
	$"shows it as an emoji, not {shown.content}"
)

phone.set("askBeforeUnembeddedLinks", false)
phone.set("hyperLink", false)
phone.set("emojiSize", "64")
phone.send("<:x:900000000000000003>"):wait()
assert(
	phone.sent().content == "https://cdn.discordapp.com/emojis/900000000000000003.webp?size=64&name=x",
	"sends a bare link in the chosen size"
)

local heard = phone.hears($"[party]({EMOJI})")
shown = phone.wait("the other person's message", || -> phone.received(heard?.id or phone.sent().id))
assert(
	shown.content == "<a:party:900000000000000001>",
	$"other people's links are emojis, not {shown.content}"
)

phone.hears($"look {STICKER}")
shown = phone.wait("a fake sticker", || -> phone.received(phone.sent().id))
assert(shown.content == "look", $"the sticker link is gone, not {shown.content}")
assert(shown.sticker_items[1].id == "900000000000000002", "it is shown as a sticker")
assert(phone.sent().content == $"look {STICKER}", "Discord keeps the original")

phone.set("transformEmoji", false)
phone.set("transformSticker", false)
shown = phone.wait("the original", fn()
	local message = phone.received(phone.sent().id)
	return message.content != "look" and message
end)
assert(shown.content == $"look {STICKER}", "turning it off brings the link back")
assert(
	phone.eval("return astral.storage.account.get('premium_type')") != "2",
	"the real account is remembered"
)
