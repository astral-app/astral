local HIDDEN_BY = { image = true, gifv = true }
local ZERO_WIDTH_SPACE = "\u{200b}"

local fn shows_picture(embeds)
	for _, embed in ipairs(type(embeds) == "table" and embeds or {}) do
		if type(embed) == "table" and HIDDEN_BY[embed.type] then
			return true
		end
	end
	return false
end

-- Discord leaves out a link that is the whole message, but keeps one with any other character next to it.
astral.messages.layer(fn(message)
	local content = type(message.content) == "string" and message.content or ""
	local link = content:match("^%s*(https?://[^%s<>]+)%s*$")
	if not link or not shows_picture(message.embeds) then
		return nil
	end
	message.content = ZERO_WIDTH_SPACE .. link
	return message
end)

-- Discord starts an edit from the text it shows, so the character has to go again.
astral.messages.hook({
	send = fn(message, context)
		local content = message.content
		if context.operation != "edit" or type(content) != "string" then
			return nil
		end
		if not content:match($"^{ZERO_WIDTH_SPACE}https?://") then
			return nil
		end
		message.content = content:sub(#ZERO_WIDTH_SPACE + 1)
		return message
	end,
})
