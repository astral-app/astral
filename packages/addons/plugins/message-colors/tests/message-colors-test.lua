local transform
astral = {
	ui = {
		text_transform = fn(func)
			transform = func
		end,
	},
}
dofile(arg[1])

local out = transform({ { text = "blurple #5865F2, pink rgb(255, 77, 109) and hsl(340, 100%, 65%) ok", color = 1 } })
assert(out[1].text == "blurple " and out[1].color == 1)
assert(out[2].text == "#5865F2" and out[2].color == 0xFF5865F2 and out[2].bg == 0x265865F2)
assert(out[3].text == ", pink ")
assert(out[4].text == "rgb(255, 77, 109)" and out[4].color == 0xFFFF4D6D)
assert(out[6].text == "hsl(340, 100%, 65%)" and out[6].color == 0xFFFF4D88)
assert(out[7].text == " ok")

assert(transform({ { text = "issue #123 and #fff" } })[2].text == "#fff")
assert(transform({ { text = "rgba(0 0 0 / 50%)" } })[1].color == 0xFF000000)
assert(transform({ { text = "nothing here, #12 or #12345 or a#abcdef" } }) == nil)
assert(transform({ { text = "#5865F2", font = "monospace" } }) == nil)
local styled = transform({ { text = "was #5865F2 before", strike = true, underline = true, scale = 1.5, bold = true, advance = 90 } })
for _, piece in ipairs(styled) do
	assert(piece.strike and piece.underline and piece.scale == 1.5 and piece.bold and piece.advance == nil, "every piece keeps its style")
end
print("message-colors ok")
