local SCHEMA = "CREATE TABLE IF NOT EXISTS logged(id TEXT PRIMARY KEY, entry TEXT NOT NULL)"
local SAVE = [[
	INSERT INTO logged(id, entry)
	SELECT json_extract(value, '$[0]'), json_extract(value, '$[1]') FROM json_each(?) WHERE true
	ON CONFLICT(id) DO UPDATE SET entry = excluded.entry
]]
local FORGET = "DELETE FROM logged WHERE id IN (SELECT value FROM json_each(?))"
local LOAD = "SELECT id, entry FROM logged ORDER BY rowid"

local log_store = {}
local is_ready = false

local fn run(task, call, ...)
	local ok, result = pcall(call, ...)
	if not ok then
		astral.log($"Failed to {task}: {result}")
		return nil
	end
	return result
end

local fn ready()
	is_ready = is_ready or run("open the message log", astral.db.exec, SCHEMA) != nil
	return is_ready
end

fn log_store.save(entries, forgotten)
	if not ready() then
		return false
	end
	if #forgotten > 0 then
		run("remove logged messages", astral.db.exec, FORGET, { astral.json.encode(astral.json.array(forgotten)) })
	end
	if #entries > 0 then
		local rows = astral.json.array()
		for _, saved in ipairs(entries) do
			rows[#rows + 1] = { saved.id, astral.json.encode(saved.entry) }
		end
		return run("save logged messages", astral.db.exec, SAVE, { astral.json.encode(rows) }) != nil
	end
	return true
end

fn log_store.load()
	local entries = {}
	for _, row in ipairs(ready() and run("read the message log", astral.db.query, LOAD) or {}) do
		local entry = astral.json.decode(row.entry)
		if type(entry) == "table" then
			entries[#entries + 1] = { id = row.id, entry = entry }
		end
	end
	return entries
end

fn log_store.clear()
	if ready() then
		run("clear the message log", astral.db.exec, "DELETE FROM logged")
	end
end

return log_store
