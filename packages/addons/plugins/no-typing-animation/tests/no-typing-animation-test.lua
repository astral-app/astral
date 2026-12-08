local styler
astral = {
	TextKind = { Typing = "typing", Mention = "mention" },
	ui = {
		style_text = fn(func)
			styler = func
		end,
	},
}
dofile(arg[1])

assert(styler({ kind = "typing", user_id = "1" }).still == true, "typing dots stay still")
assert(styler({ kind = "mention", text = "@a" }) == nil, "other text is left alone")
print("no-typing-animation ok")
