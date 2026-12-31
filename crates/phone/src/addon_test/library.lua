local enums, chunk, debug = ...
local PATIENCE = 15
local SETTLE = 0.3

local function line_of_test()
	local level = 2
	while true do
		local info = debug.getinfo(level, "Sl")
		if not info then
			return nil
		end
		if info.source == chunk then
			return info.currentline
		end
		level = level + 1
	end
end

local bench = setmetatable({}, {
	__index = function(_, act)
		return function(...)
			local done, answer = coroutine.yield(act, line_of_test(), { ... })
			if not done then
				error(answer, 3)
			end
			return answer
		end
	end,
})

os = { clock = bench.clock, time = bench.time }

astral = load("return " .. enums, "=enums")()
phone = {}

function phone.settle()
	local done = os.clock() + SETTLE
	repeat
		bench.tick()
	until os.clock() > done
end

function phone.wait(what, done)
	local deadline = os.clock() + PATIENCE
	while true do
		local value = done()
		if value then
			return value
		end
		if os.clock() > deadline then
			error(what .. " never came", 2)
		end
		bench.tick()
	end
end

local Exchange = {}
Exchange.__index = Exchange

function Exchange:answer()
	return bench.answer(self.id)
end

function Exchange:held()
	phone.settle()
	return self:answer() == nil
end

function Exchange:wait()
	return phone.wait("the answer to " .. self.route, function()
		return self:answer()
	end)
end

function phone.request(method, route, body)
	return setmetatable({ id = bench.request(method, route, body), route = route }, Exchange)
end

function phone.channel()
	return bench.facts().channel
end

function phone.channels()
	return bench.facts().channels
end

function phone.me()
	return bench.facts().me
end

function phone.friend()
	for _, person in ipairs(bench.facts().people) do
		if person.id ~= phone.me() and not person.bot then
			return person.id
		end
	end
end

local nonces = 0

function phone.nonce()
	nonces = nonces + 1
	return tostring(((os.time() * 1000 - 1420070400000) << 22) + nonces)
end

function phone.send(content, fields)
	local body = { content = content, nonce = phone.nonce(), tts = false, flags = 0 }
	for key, value in pairs(fields or {}) do
		body[key] = value
	end
	return phone.request("POST", "/channels/" .. phone.channel() .. "/messages", body)
end

function phone.messages()
	return bench.messages("server", phone.channel())
end

function phone.sent()
	local messages = phone.messages()
	return messages[#messages]
end

function phone.received(id)
	for _, message in ipairs(bench.messages("client", phone.channel())) do
		if message.id == id then
			return message
		end
	end
end

function phone.hears(content, fields)
	local command = { kind = "message", user = phone.friend(), content = content }
	for key, value in pairs(fields or {}) do
		command[key] = value
	end
	local message = bench.act(command)
	bench.tick()
	return message
end

function phone.view_as(roles)
	bench.view_as(roles)
	bench.tick()
end

function phone.change_channel(fields)
	bench.change_channel(phone.channel(), fields)
	bench.tick()
end

function phone.network(mode)
	bench.network(mode)
	bench.tick()
end

function phone.act(command)
	local done = bench.act(command)
	bench.tick()
	return done
end

function phone.gateway(kind, data)
	bench.gateway(kind, data)
	bench.tick()
end

function phone.set(key, value)
	bench.set(key, value)
	bench.tick()
end

function phone.press(label)
	phone.wait("a control named " .. label, function()
		return bench.press(label)
	end)
	bench.tick()
end

function phone.catch_up()
	bench.fall_behind()
	phone.settle()
	return bench.catch_up()
end

phone.shows = bench.shows
phone.eval = bench.eval

return function(test)
	local failed_at
	local passed, message = xpcall(test, function(message)
		failed_at = line_of_test()
		return message
	end)
	return passed, message, failed_at
end
