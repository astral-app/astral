local SPAMMER = 1048576

local fn message(id, author, extra)
	local data = {
		id = id,
		channel_id = phone.channel(),
		author = author,
		content = $"message {id}",
		type = 0,
		flags = 0,
		timestamp = "2026-12-05T12:00:00.000000+00:00",
		edited_timestamp = "2026-12-05T12:00:00.000000+00:00",
		embeds = {},
		attachments = {},
		mentions = {},
		mention_roles = {},
	}
	for key, value in pairs(extra or {}) do
		data[key] = value
	end
	return data
end

local fn author(id, flags)
	return { id = id, username = $"person{id}", global_name = "Person", discriminator = "0", public_flags = flags }
end

local fn arrives(data)
	phone.gateway(astral.DispatchType.MessageCreate, data)
	return assert(phone.received(data.id), "the message arrives")
end

local answered = message("1580000000000009001", author("2", SPAMMER))
local spam = arrives(message("1580000000000009002", author("1", SPAMMER + 64), { referenced_message = answered }))
assert(spam.author.public_flags == 64, "only the spammer flag is cleared")
assert(spam.referenced_message.author.public_flags == 0, "replies are cleared too")

local clean = arrives(message("1580000000000009003", author("3", 64)))
assert(clean.author.public_flags == 64, "clean messages pass untouched")
