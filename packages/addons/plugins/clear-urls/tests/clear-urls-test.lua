local clean
astral = {
	messages = {
		transform = fn(func)
			clean = func
		end,
	},
}
dofile(arg[1])

local fn cleaned(url)
	return clean(url) or url
end

local kept = {
	"https://calendar.google.com/calendar/u/0?cid=ABC",
	"https://maps.google.com/?cid=123",
	"https://www.youtube.com/playlist?list=PL123",
	"https://www.amazon.de/b?node=77028031",
	"https://example.com/shop?siteId=4&assetId=9&campaign_id=2",
	"https://example.com/?a=1&s=2&t=3",
}
for _, url in ipairs(kept) do
	assert(cleaned(url) == url, url)
end

local post = "https://x.com/user/status/1"
assert(cleaned($"{post}?s=20&t=abc") == post)
assert(cleaned($"{post}?a=UHJvZmlsZQ") == post)
assert(cleaned($"look <{post}?ref_src=twsrc>, ok") == $"look <{post}>, ok")
assert(cleaned("https://mobile.twitter.com/user/status/1?s=20") == "https://mobile.twitter.com/user/status/1")
assert(cleaned("https://www.youtube.com/watch?v=abc&list=PL1&si=xyz") == "https://www.youtube.com/watch?v=abc&list=PL1")
assert(cleaned("https://music.youtube.com/watch?v=abc&si=xyz") == "https://music.youtube.com/watch?v=abc")
assert(cleaned("https://youtu.be/abc?si=xyz&t=30") == "https://youtu.be/abc?t=30")
assert(cleaned("https://example.com/?utm_source=a&id=1&fbclid=b") == "https://example.com/?id=1")
print("clear-urls ok")
