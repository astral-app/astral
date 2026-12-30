local M = {}

local OPEN, CLOSE = "⟦", "⟧"
local MARK = $"{OPEN}%s*(%d+)%s*{CLOSE}"
local FIRST_SPACED_LETTER, LAST_SPACED_LETTER = 0xC0, 0x10FF

local CODE_START = "^[`<@h\xE2]"
local CODES = {
	"^```.-```",
	"^`[^`\n]+`",
	"^<@[!&]?%d+>",
	"^<#%d+>",
	"^<a?:[%w_]+:%d+>",
	"^<t:%-?%d+:?%a?>",
	"^</[^>\n]+:%d+>",
	"^<id:%a+>",
	"^<https?://[^%s>]+>",
	"^https?://[^%s<>]+",
	"^@everyone",
	"^@here",
	$"^{MARK}",
}

local fn is_letter(code)
	if code < 0x80 then
		return utf8.char(code):find("^[%w_]$") != nil
	end
	return code >= FIRST_SPACED_LETTER and code <= LAST_SPACED_LETTER
end

local fn code_before(text, position)
	local start = position > 1 and utf8.offset(text, -1, position)
	return start and utf8.codepoint(text, start) or 0
end

local fn code_at(text, position)
	return position <= #text and utf8.codepoint(text, position) or 0
end

local fn is_whole_word(text, start, finish)
	local begins = not (is_letter(code_before(text, start)) and is_letter(code_at(text, start)))
	return begins
		and not (is_letter(code_before(text, finish + 1)) and is_letter(code_at(text, finish + 1)))
end

local fn word_end(text, lowered, position, words)
	for _, word in ipairs(words) do
		local finish = position + #word - 1
		if lowered:sub(position, finish) == word and is_whole_word(text, position, finish) then
			return finish
		end
	end
	return nil
end

local fn code_end(text, position)
	if not text:find(CODE_START, position) then
		return nil
	end
	for _, pattern in ipairs(CODES) do
		local finish = select(2, text:find(pattern, position))
		if finish then
			return finish
		end
	end
	return nil
end

fn M.words(list)
	local words, seen = {}, {}
	for entry in list:gmatch("[^,\n]+") do
		local word = entry:match("^%s*(.-)%s*$")
		local lowered = word:lower()
		if word != "" and not seen[lowered] then
			seen[lowered] = true
			words[#words + 1] = word
		end
	end
	return words
end

local fn longest_first(words)
	local lowered = {}
	for index, word in ipairs(words) do
		lowered[index] = word:lower()
	end
	table.sort(lowered, |left, right| -> #left > #right)
	return lowered
end

fn M.hide(text, words)
	if not utf8.len(text) then
		return text, {}
	end
	local lowered, wanted = text:lower(), longest_first(words)
	local parts, kept, position, copied = {}, {}, 1, 1
	while position <= #text do
		local finish = code_end(text, position) or word_end(text, lowered, position, wanted)
		if finish then
			kept[#kept + 1] = text:sub(position, finish)
			parts[#parts + 1] = text:sub(copied, position - 1)
			parts[#parts + 1] = $"{OPEN}{#kept}{CLOSE}"
			position, copied = finish + 1, finish + 1
		else
			position = utf8.offset(text, 2, position) or #text + 1
		end
	end
	parts[#parts + 1] = text:sub(copied)
	return table.concat(parts), kept
end

fn M.restore(text, kept)
	return (text:gsub(MARK, |number| -> kept[tonumber(number)] or ""))
end

fn M.has_words(text)
	return text:gsub(MARK, ""):find("[%w\x80-\xFF]") != nil
end

local fn mark_counts(text)
	local counts = {}
	for number in text:gmatch(MARK) do
		counts[number] = (counts[number] or 0) + 1
	end
	return counts
end

fn M.around_lost(sent, answer)
	local answered = mark_counts(answer)
	local parts, start, lost = {}, 1, false
	for before, number, after in sent:gmatch($"(){MARK}()") do
		if answered[number] != 1 then
			parts[#parts + 1] = sent:sub(start, before - 1)
			parts[#parts + 1] = sent:sub(before, after - 1)
			start, lost = after, true
		end
	end
	if not lost then
		return nil
	end
	parts[#parts + 1] = sent:sub(start)
	return parts
end

fn M.before_cut_mark(text)
	local open = text:match($"(){OPEN}%d*$")
	return open and open > 1 and text:sub(1, open - 1) or text
end

return M
