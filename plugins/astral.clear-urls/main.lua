local public = require("rules")

local rules = {
	"action_object_map",
	"action_type_map",
	"action_ref_map",
	"spm@*.aliexpress.com",
	"scm@*.aliexpress.com",
	"aff_platform",
	"aff_trace_key",
	"algo_expid@*.aliexpress.*",
	"algo_pvid@*.aliexpress.*",
	"btsid",
	"ws_ab_test",
	"pd_rd_*@amazon.*",
	"_encoding@amazon.*",
	"psc@amazon.*",
	"tag@amazon.*",
	"ref_@amazon.*",
	"pf_rd_*@amazon.*",
	"pf@amazon.*",
	"crid@amazon.*",
	"keywords@amazon.*",
	"sprefix@amazon.*",
	"sr@amazon.*",
	"ie@amazon.*",
	"qid@amazon.*",
	"callback@bilibili.com",
	"cvid@bing.com",
	"form@bing.com",
	"sk@bing.com",
	"sp@bing.com",
	"sc@bing.com",
	"qs@bing.com",
	"pq@bing.com",
	"sc_cid",
	"mkt_tok",
	"trk@*.linkedin.com",
	"trkCampaign@*.linkedin.com",
	"ga_*",
	"gclid",
	"gclsrc",
	"hmb_campaign",
	"hmb_medium",
	"hmb_source",
	"spReportId",
	"spJobID",
	"spUserID",
	"spMailingID",
	"itm_*",
	"s_cid",
	"elqTrackId",
	"elqTrack",
	"mc_cid",
	"mc_eid",
	"pk_*",
	"sc_campaign",
	"sc_channel",
	"sc_content",
	"sc_medium",
	"sc_outcome",
	"sc_geo",
	"sc_country",
	"nr_email_referer",
	"vero_conv",
	"vero_id",
	"yclid",
	"_openstat",
	"mbid",
	"cmpid",
	"hash@ebay.*",
	"fb_action_ids",
	"fb_action_types",
	"fb_ref",
	"fb_source",
	"fbclid",
	"refsrc@facebook.com",
	"hrc@facebook.com",
	"gs_l",
	"gs_lcp@google.*",
	"gws_rd@google.*",
	"ved@google.*",
	"ei@google.*",
	"sei@google.*",
	"gs_gbg@google.*",
	"gs_mss@google.*",
	"gs_rn@google.*",
	"_hsenc",
	"_hsmi",
	"__hssc",
	"__hstc",
	"hsCtaTracking",
	"source@sourceforge.net",
	"position@sourceforge.net",
	"t@*.twitter.com",
	"s@*.twitter.com",
	"ref_*@*.twitter.com",
	"a@*.twitter.com",
	"t@*.x.com",
	"s@*.x.com",
	"ref_*@*.x.com",
	"a@*.x.com",
	"tt_medium",
	"tt_content",
	"lr@yandex.*",
	"redircnt@yandex.*",
	"feature@*.youtube.com",
	"kw@*.youtube.com",
	"si@*.youtube.com",
	"si@youtu.be",
	"wt_zmc",
	"utm_source",
	"utm_content",
	"utm_medium",
	"utm_campaign",
	"utm_term",
	"si@open.spotify.com",
	"igsh",
	"igshid",
	"share_id@reddit.com",
}

local fn wildcard(pattern, value)
	local pattern_index = 1
	local value_index = 1
	while true do
		local star = pattern:find("*", pattern_index, true)
		if not star then
			local suffix = pattern:sub(pattern_index)
			if value:sub(value_index, value_index + #suffix - 1) != suffix then
				return false
			end
			return value_index + #suffix - 1 == #value
		end
		local literal = pattern:sub(pattern_index, star - 1)
		if value:sub(value_index, value_index + #literal - 1) != literal then
			return false
		end
		value_index += #literal
		local next_star = pattern:find("*", star + 1, true)
		local next_literal = pattern:sub(star + 1, next_star and next_star - 1 or #pattern)
		if next_literal == "" then
			return value_index <= #value
		end
		local found = value:find(next_literal, value_index, true)
		if not found then
			return false
		end
		value_index = found + #next_literal
		pattern_index = star + 1 + #next_literal
		if not next_star then
			return value:sub(-#next_literal) == next_literal
		end
	end
end

local fn decode_key(value)
	return value:gsub("%+", " "):gsub("%%(%x%x)", |hex| -> string.char(tonumber(hex, 16)))
end

local fn rule_matches(rule, key, host)
	local separator = rule:find("@", 1, true)
	local parameter = separator and rule:sub(1, separator - 1) or rule
	if not wildcard(parameter, key) then
		return false
	end
	if not separator then
		return true
	end
	local pattern = rule:sub(separator + 1):lower()
	local normalized_host = host:lower():gsub("^www%.", "")
	if pattern:sub(1, 2) == "*." then
		local suffix = pattern:sub(3)
		local candidate = normalized_host
		while true do
			if wildcard(suffix, candidate) then
				return true
			end
			local dot = candidate:find(".", 1, true)
			if not dot then
				return false
			end
			candidate = candidate:sub(dot + 1)
		end
	end
	return wildcard(pattern, normalized_host)
end

local fn matches_any(patterns, value)
	for _, pattern in ipairs(patterns or {}) do
		if value:find(pattern) then
			return true
		end
	end
	return false
end

local fn providers_for(url)
	local found = {}
	for _, provider in ipairs(public.providers) do
		if (not provider.urls or matches_any(provider.urls, url)) and not matches_any(provider.except, url) then
			found[#found + 1] = provider
		end
	end
	return found
end

local fn is_tracking(providers, key)
	for _, provider in ipairs(providers) do
		for _index, pattern in ipairs(provider.keys or {}) do
			if key:find($"^{pattern}$") then
				return true
			end
		end
	end
	return false
end

local fn clean_path(providers, path)
	for _, provider in ipairs(providers) do
		for _index, pattern in ipairs(provider.raw or {}) do
			path = path:gsub(pattern, "")
		end
	end
	return path
end

local fn clean_url(value)
	local scheme, authority, rest = value:match("^(https?://)([^/%?#]+)(.*)$")
	if not authority then
		return value
	end
	local host = authority:match("([^@]+)$") or authority
	if host:sub(1, 1) == "[" then
		host = host:match("^(%b[])") or host
	else
		host = host:match("^[^:]+") or host
	end
	local before_fragment, fragment = rest:match("^(.-)(#.*)$")
	if not before_fragment then
		before_fragment, fragment = rest, ""
	end
	local path, query = before_fragment:match("^(.-)%?(.*)$")
	local providers = providers_for(value:lower())
	path = clean_path(providers, path or before_fragment)
	if not query then
		return scheme .. authority .. path .. fragment
	end
	local kept = {}
	local position = 1
	while position <= #query do
		local query_separator = query:find("&", position, true)
		local item = query:sub(position, query_separator and query_separator - 1 or #query)
		local key = decode_key(item:match("^([^=]*)") or "")
		local remove = is_tracking(providers, key:lower())
		for _, rule in ipairs(remove and {} or rules) do
			if rule_matches(rule, key, host) then
				remove = true
				break
			end
		end
		if not remove then
			kept[#kept + 1] = item
		end
		if not query_separator then
			break
		end
		position = query_separator + 1
	end
	local query_text = table.concat(kept, "&")
	return scheme .. authority .. path .. (query_text != "" and $"?{query_text}" or "") .. fragment
end

local fn clean_urls(content)
	local output = {}
	local position = 1
	while true do
		local start = content:find("https?://", position)
		if not start then
			output[#output + 1] = content:sub(position)
			break
		end
		output[#output + 1] = content:sub(position, start - 1)
		local stop = content:find("[%s<>]", start)
		local finish = stop and stop - 1 or #content
		local link = content:sub(start, finish)
		local trailing = link:match("([%.,:;\"')%]%}]+)$") or ""
		local core = #trailing > 0 and link:sub(1, #link - #trailing) or link
		output[#output + 1] = clean_url(core) .. trailing
		position = finish + 1
	end
	return table.concat(output)
end

astral.messages.transform(fn(content)
	local cleaned = clean_urls(content)
	if cleaned != content then
		return cleaned
	end
end, { required = true })
