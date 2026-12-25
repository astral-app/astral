local clean
package.path = arg[1]:gsub("main%.lua$", "?.lua") .. ";" .. package.path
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
assert(cleaned("https://mobile.twitter.com/user/status/1?s=20") == "https://mobile.twitter.com/user/status/1", cleaned("https://mobile.twitter.com/user/status/1?s=20"))
assert(cleaned("https://www.youtube.com/watch?v=abc&list=PL1&si=xyz") == "https://www.youtube.com/watch?v=abc&list=PL1", cleaned("https://www.youtube.com/watch?v=abc&list=PL1&si=xyz"))
assert(cleaned("https://music.youtube.com/watch?v=abc&si=xyz") == "https://music.youtube.com/watch?v=abc", cleaned("https://music.youtube.com/watch?v=abc&si=xyz"))
assert(cleaned("https://youtu.be/abc?si=xyz&t=30") == "https://youtu.be/abc?t=30", cleaned("https://youtu.be/abc?si=xyz&t=30"))
assert(cleaned("https://example.com/?utm_source=a&id=1&fbclid=b") == "https://example.com/?id=1", cleaned("https://example.com/?utm_source=a&id=1&fbclid=b"))
assert(cleaned("https://www.amazon.de/dp/B01/ref=sr_1_1?dib=abc&th=1") == "https://www.amazon.de/dp/B01?th=1", cleaned("https://www.amazon.de/dp/B01/ref=sr_1_1?dib=abc&th=1"))
assert(cleaned("https://www.tiktok.com/@a/video/1?_r=1&_t=abc") == "https://www.tiktok.com/@a/video/1", cleaned("https://www.tiktok.com/@a/video/1?_r=1&is_from_webapp=1"))
assert(cleaned("https://docs.google.com/forms/d/1/viewform?usg=x") == "https://docs.google.com/forms/d/1/viewform?usg=x", cleaned("https://docs.google.com/forms/d/1/viewform?usg=x"))
print("clear-urls ok")
