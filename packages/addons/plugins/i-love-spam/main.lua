local SPAMMER = 1048576

local fn without_spammer(flags)
	local value = tonumber(flags)
	if not value or math.floor(value / SPAMMER) % 2 == 0 then
		return flags, false
	end
	return value - SPAMMER, true
end

local fn clear_user(user)
	if type(user) != "table" then
		return false
	end
	local changed = false
	for _, key in ipairs({ "public_flags", "flags" }) do
		local flags, cleared = without_spammer(user[key])
		if cleared then
			user[key] = flags
			changed = true
		end
	end
	return changed
end

local fn clear_message(message)
	if type(message) != "table" then
		return false
	end
	local changed = clear_user(message.author)
	for user in astral.each(message.mentions) do
		changed = clear_user(user) or changed
	end
	if type(message.referenced_message) == "table" then
		changed = clear_message(message.referenced_message) or changed
	end
	return changed
end

local fn clear_users(users)
	local changed = false
	for user in astral.each(users) do
		changed = clear_user(user) or changed
	end
	return changed
end

astral.messages.hook({
	receive = |message| -> clear_message(message) and message or nil,
})

astral.events.on(astral.Event.Gateway, fn(event)
	return clear_users(event.data.users) and event.data or nil
end, { astral.DispatchType.Ready, astral.DispatchType.ReadySupplemental, checked = true })
