local keep = require("lib.keep")

local M = {}

local SENTENCE_ENDS = { "\n", "[.!?]%s", "。", "！", "？", "%s" }

local fn whole_characters(text, bytes)
	while bytes > 1 and (text:byte(bytes + 1) or 0) & 0xC0 == 0x80 do
		bytes -= 1
	end
	return bytes
end

local fn last_end(text, pattern)
	local finish, search = nil, 1
	while true do
		local _, found = text:find(pattern, search)
		if not found then
			return finish
		end
		finish, search = found, found + 1
	end
end

local fn first_piece(text, limit)
	if #text <= limit then
		return text
	end
	local head = keep.before_cut_mark(text:sub(1, whole_characters(text, limit)))
	for _, pattern in ipairs(SENTENCE_ENDS) do
		local finish = last_end(head, pattern)
		if finish then
			return head:sub(1, finish)
		end
	end
	return head
end

fn M.with_gap(piece)
	local before, text, after = piece:match("^(%s*)(.-)(%s*)$")
	return { before = before, text = text, after = after }
end

fn M.split(text, limit)
	local pieces = {}
	while text != "" do
		local piece = first_piece(text, limit)
		pieces[#pieces + 1] = piece
		text = text:sub(#piece + 1)
	end
	return pieces
end

return M
