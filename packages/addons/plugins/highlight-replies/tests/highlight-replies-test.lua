local rule

astral = {
	Fact = { ReplyToMe = "reply_to_me" },
	TextKind = { Message = "message" },
	Color = {
		Blurple = {
			with_alpha = |_, alpha| -> alpha * 0x1000000 + 0x5865F2,
		},
	},
	ui = {
		style_text = fn(value)
			rule = value
		end,
	},
}

dofile(arg[1])

assert(rule.kind == "message" and rule.color == 0x605865F2)
assert(#rule.when == 1 and rule.when[1].fact == "reply_to_me" and rule.when[1].is == true)

print("highlight-replies ok")
