return {
	source = "https://github.com/ClearURLs/Rules",
	license = "LGPL-3.0",
	providers = {
		{
			urls = { "^https?://amazon%.[a-z][a-z.]+", "^https?://[a-z0-9.%-]*%.amazon%.[a-z][a-z.]+" },
			keys = { "p[fd]_rd_[a-z]*", "qid", "sr", "srs", "__mk_[a-z]_[a-z]", "__mk_[a-z]_[a-z][a-z]", "__mk_[a-z]_[a-z][a-z][a-z]", "__mk_[a-z][a-z]_[a-z]", "__mk_[a-z][a-z]_[a-z][a-z]", "__mk_[a-z][a-z]_[a-z][a-z][a-z]", "__mk_[a-z][a-z][a-z]_[a-z]", "__mk_[a-z][a-z][a-z]_[a-z][a-z]", "__mk_[a-z][a-z][a-z]_[a-z][a-z][a-z]", "spia", "ms3_c", "[a-z%%0-9]*ie", "refrid", "colid", "coliid", "[^a-z%%0-9]adid", "qualifier", "_encoding", "smid", "field%-lbr_brands_browse%-bin", "ref", "ref_", "sprefix", "crid", "keywords", "cv_ct_[a-z][a-z]*", "linkcode", "creativeasin", "ascsubtag", "aaxitk", "hsa_cr_id", "sb%-ci%-[a-z][a-z]*", "rnid", "dchild", "camp", "creative", "content%-id", "dib", "dib_tag", "social_share", "starsleft", "skiptwisterog" },
			raw = { "/ref%=[^/%?]*" },
			except = { "^https?://amazon%.[a-z][a-z.]+/gp/.-redirector.html", "^https?://amazon%.[a-z][a-z.]+/gp/.-cart/ajax%-update.html", "^https?://amazon%.[a-z][a-z.]+/gp/.-video/api/", "^https?://[a-z0-9.%-]*%.amazon%.[a-z][a-z.]+/gp/.-redirector.html", "^https?://[a-z0-9.%-]*%.amazon%.[a-z][a-z.]+/gp/.-cart/ajax%-update.html", "^https?://[a-z0-9.%-]*%.amazon%.[a-z][a-z.]+/gp/.-video/api/", "^https?://amazon%.[a-z][a-z.]+/hz/reviews%-render/ajax/", "^https?://amazon%.[a-z][a-z.]+/message%-us%?", "^https?://amazon%.[a-z][a-z.]+/s%?", "^https?://[a-z0-9.%-]*%.amazon%.[a-z][a-z.]+/hz/reviews%-render/ajax/", "^https?://[a-z0-9.%-]*%.amazon%.[a-z][a-z.]+/message%-us%?", "^https?://[a-z0-9.%-]*%.amazon%.[a-z][a-z.]+/s%?" },
		},
		{
			urls = { "^https?://msn%.com", "^https?://[a-z0-9.%-]*%.msn%.com" },
			keys = { "cvid", "ocid" },
		},
		{
			urls = { "^https?://amazon%.[a-z][a-z.]+/s%?", "^https?://[a-z0-9.%-]*%.amazon%.[a-z][a-z.]+/s%?" },
			keys = { "p[fd]_rd_[a-z]*", "qid", "sr", "srs", "__mk_[a-z]_[a-z]", "__mk_[a-z]_[a-z][a-z]", "__mk_[a-z]_[a-z][a-z][a-z]", "__mk_[a-z][a-z]_[a-z]", "__mk_[a-z][a-z]_[a-z][a-z]", "__mk_[a-z][a-z]_[a-z][a-z][a-z]", "__mk_[a-z][a-z][a-z]_[a-z]", "__mk_[a-z][a-z][a-z]_[a-z][a-z]", "__mk_[a-z][a-z][a-z]_[a-z][a-z][a-z]", "spia", "ms3_c", "[a-z%%0-9]*ie", "refrid", "colid", "coliid", "[^a-z%%0-9]adid", "qualifier", "_encoding", "smid", "field%-lbr_brands_browse%-bin", "ref", "ref_", "th", "sprefix", "crid", "cv_ct_[a-z][a-z]*", "linkcode", "creativeasin", "ascsubtag", "aaxitk", "hsa_cr_id", "sb%-ci%-[a-z][a-z]*", "rnid", "dchild", "camp", "creative" },
			raw = { "/ref%=[^/%?]*" },
		},
		{
			urls = { "^https?://google%.[a-z][a-z.]+", "^https?://[a-z0-9.%-]*%.google%.[a-z][a-z.]+" },
			keys = { "ved", "bi[a-z]*", "gfe_[a-z]*", "ei", "source", "gs_[a-z]*", "site", "oq", "esrc", "uact", "cd", "cad", "gws_[a-z]*", "atyp", "vet", "_u", "je", "dcr", "ie", "sei", "dpr", "btn[a-z]*", "usg", "aqs", "sourceid", "sxsrf", "rlz", "i%-would%-rather%-use%-firefox", "pcampaignid", "sca_esv", "sca_upv", "iflsig", "fbs", "ictx", "cshid" },
			except = { "^https?://mail%.google%.com/mail/u/", "^https?://accounts%.google%.com/o/oauth2/", "^https?://accounts%.google%.com/signin/oauth/", "^https?://docs%.google%.[a-z][a-z.]+", "^https?://accounts%.google%.[a-z][a-z.]+", "^https?://[a-z0-9%-%.]*chat%.google%.com/videoplayback", "^https?://[a-z0-9%-%.]*drive%.google%.com/videoplayback", "^https?://google%.[a-z][a-z.]+/drive/", "^https?://google%.[a-z][a-z.]+/upload/drive/", "^https?://[a-z0-9.%-]*%.google%.[a-z][a-z.]+/drive/", "^https?://[a-z0-9.%-]*%.google%.[a-z][a-z.]+/upload/drive/", "^https?://news%.google%.com.*%?hl%=.", "^https?://google%.[a-z][a-z.]+/s%?tbm%=map.-gs_[a-z]*%=.", "^https?://[a-z0-9.%-]*%.google%.[a-z][a-z.]+/s%?tbm%=map.-gs_[a-z]*%=.", "^https?://google%.[a-z][a-z.]+/complete/search", "^https?://google%.[a-z][a-z.]+/setprefs", "^https?://google%.[a-z][a-z.]+/searchbyimage", "^https?://[a-z0-9.%-]*%.google%.[a-z][a-z.]+/complete/search", "^https?://[a-z0-9.%-]*%.google%.[a-z][a-z.]+/setprefs", "^https?://[a-z0-9.%-]*%.google%.[a-z][a-z.]+/searchbyimage", "^https?://google%.[a-z][a-z.]+/appsactivity", "^https?://google%.[a-z][a-z.]+/aclk%?", "^https?://[a-z0-9.%-]*%.google%.[a-z][a-z.]+/appsactivity", "^https?://[a-z0-9.%-]*%.google%.[a-z][a-z.]+/aclk%?", "^https?://google%.[a-z][a-z.]+/safebrowsing/[^%&][^%&]*", "^https?://google%.[a-z][a-z.]+/safe%-browsing/[^%&][^%&]*", "^https?://[a-z0-9.%-]*%.google%.[a-z][a-z.]+/safebrowsing/[^%&][^%&]*", "^https?://[a-z0-9.%-]*%.google%.[a-z][a-z.]+/safe%-browsing/[^%&][^%&]*", "^https?://google%.[a-z][a-z.]+/async/.*", "^https?://[a-z0-9.%-]*%.google%.[a-z][a-z.]+/async/.*" },
		},
		{
			keys = { "utm", "utm_[a-z_]*", "mtm", "mtm_[a-z_]*", "ga_[a-z_][a-z_]*", "yclid", "_openstat", "fb_action_types", "fb_action_ids", "fb_source", "fb_ref", "fbclid", "action_object_map", "action_type_map", "action_ref_map", "gs_l", "mkt_tok", "hmb_campaign", "hmb_medium", "hmb_source", "gclid", "srsltid", "otm_[a-z_]*", "cmpid", "os_ehash", "_ga", "_gl", "__twitter_impression", "wtmc", "wtzmc", "wt_mc", "wt_zmc", "wtrid", "mc", "[a-z]mc", "dclid", "echobox", "spm", "vn_[a-z_]*", "tracking_source", "ceneo_spo", "itm_campaign", "itm_medium", "itm_source", "__hsfp", "__hssc", "__hstc", "_hsenc", "__s", "hsctatracking", "mc_eid", "mc_cid", "mc_tc", "ml_subscriber", "ml_subscriber_hash", "msclkid", "oly_anon_id", "oly_enc_id", "rb_clickid", "s_cid", "vero_conv", "vero_id", "wickedid", "twclid" },
			except = { "^https?://matrix%.org/_matrix/", "^https?://[a-z0-9.%-]*%.matrix%.org/_matrix/", "^https?://cloudflare%.com", "^https?://prismic%.io", "^https?://tangerine%.ca", "^https?://gitlab%.com", "^https?://[a-z0-9.%-]*%.cloudflare%.com", "^https?://[a-z0-9.%-]*%.prismic%.io", "^https?://[a-z0-9.%-]*%.tangerine%.ca", "^https?://[a-z0-9.%-]*%.gitlab%.com", "^https?://myaccount.google%.[a-z][a-z.]+", "^https?://accounts.google%.[a-z][a-z.]+", "^https?://gcsip%.com[^%?]*%?.-ref%=.", "^https?://gcsip%.com[^%?]*%?.-ref_%=.", "^https?://gcsip%.com[^%?]*%?.-%&ref%=.", "^https?://gcsip%.com[^%?]*%?.-%&ref_%=.", "^https?://gcsip%.nl[^%?]*%?.-ref%=.", "^https?://gcsip%.nl[^%?]*%?.-ref_%=.", "^https?://gcsip%.nl[^%?]*%?.-%&ref%=.", "^https?://gcsip%.nl[^%?]*%?.-%&ref_%=.", "^https?://[a-z0-9.%-]*%.gcsip%.com[^%?]*%?.-ref%=.", "^https?://[a-z0-9.%-]*%.gcsip%.com[^%?]*%?.-ref_%=.", "^https?://[a-z0-9.%-]*%.gcsip%.com[^%?]*%?.-%&ref%=.", "^https?://[a-z0-9.%-]*%.gcsip%.com[^%?]*%?.-%&ref_%=.", "^https?://[a-z0-9.%-]*%.gcsip%.nl[^%?]*%?.-ref%=.", "^https?://[a-z0-9.%-]*%.gcsip%.nl[^%?]*%?.-ref_%=.", "^https?://[a-z0-9.%-]*%.gcsip%.nl[^%?]*%?.-%&ref%=.", "^https?://[a-z0-9.%-]*%.gcsip%.nl[^%?]*%?.-%&ref_%=.", "^https?://[^/][^/]*/[^/][^/]*/[^/][^/]*/%-/refs/switch[^%?]*%?.-ref%=.", "^https?://[^/][^/]*/[^/][^/]*/[^/][^/]*/%-/refs/switch[^%?]*%?.-ref_%=.", "^https?://[^/][^/]*/[^/][^/]*/[^/][^/]*/%-/refs/switch[^%?]*%?.-%&ref%=.", "^https?://[^/][^/]*/[^/][^/]*/[^/][^/]*/%-/refs/switch[^%?]*%?.-%&ref_%=.", "^https?://bugtracker%.[^/]*/[^%?][^%?]*%?.-ref%=[^/%?%&]*", "^https?://bugtracker%.[^/]*/[^%?][^%?]*%?.-ref_%=[^/%?%&]*", "^https?://bugtracker%.[^/]*/[^%?][^%?]*%?.-%&ref%=[^/%?%&]*", "^https?://bugtracker%.[^/]*/[^%?][^%?]*%?.-%&ref_%=[^/%?%&]*", "^https?://comment%-cdn%.9gag%.com/.-comment%-list.json%?", "^https?://battle%.net/login", "^https?://[a-z0-9.%-]*%.battle%.net/login", "^https?://blizzard%.com/oauth2", "^https?://kreditkarten%-banking%.lbb%.de", "^https?://www%.tinkoff%.ru", "^https?://www%.cyberport%.de/adscript%.php", "^https?://tweakers%.net/ext/lt%.dsp%?.-ref%=.", "^https?://tweakers%.net/ext/lt%.dsp%?.-ref_%=.", "^https?://tweakers%.net/ext/lt%.dsp%?.-%&ref%=.", "^https?://tweakers%.net/ext/lt%.dsp%?.-%&ref_%=.", "^https?://[a-z0-9.%-]*%.tweakers%.net/ext/lt%.dsp%?.-ref%=.", "^https?://[a-z0-9.%-]*%.tweakers%.net/ext/lt%.dsp%?.-ref_%=.", "^https?://[a-z0-9.%-]*%.tweakers%.net/ext/lt%.dsp%?.-%&ref%=.", "^https?://[a-z0-9.%-]*%.tweakers%.net/ext/lt%.dsp%?.-%&ref_%=.", "^https?://git%.[^/]*/[^%?][^%?]*%?.-ref%=[^/%?%&]*", "^https?://git%.[^/]*/[^%?][^%?]*%?.-ref_%=[^/%?%&]*", "^https?://git%.[^/]*/[^%?][^%?]*%?.-%&ref%=[^/%?%&]*", "^https?://git%.[^/]*/[^%?][^%?]*%?.-%&ref_%=[^/%?%&]*", "^https?://gitlab%.[^/]*/[^%?][^%?]*%?.-ref%=[^/%?%&]*", "^https?://gitlab%.[^/]*/[^%?][^%?]*%?.-ref_%=[^/%?%&]*", "^https?://gitlab%.[^/]*/[^%?][^%?]*%?.-%&ref%=[^/%?%&]*", "^https?://gitlab%.[^/]*/[^%?][^%?]*%?.-%&ref_%=[^/%?%&]*", "^https?://amazon%.[a-z][a-z.]+/message%-us%?", "^https?://[a-z0-9.%-]*%.amazon%.[a-z][a-z.]+/message%-us%?", "^https?://authorization%.td%.com", "^https?://support%.steampowered%.com", "^https?://privacy%.vakmedianet%.nl/.-ref%=", "^https?://sso%.serverplan%.com/manage2fa/check%?ref%=", "^https?://login%.meijer%.com/.-%?ref%=", "^https?://facebook%.com/login_alerts/", "^https?://facebook%.com/ajax/", "^https?://facebook%.com/should_add_browser/", "^https?://[a-z0-9.%-]*%.facebook%.com/login_alerts/", "^https?://[a-z0-9.%-]*%.facebook%.com/ajax/", "^https?://[a-z0-9.%-]*%.facebook%.com/should_add_browser/", "^https?://facebook%.com/groups/member_bio/bio_dialog/", "^https?://[a-z0-9.%-]*%.facebook%.com/groups/member_bio/bio_dialog/", "^https?://api%.taiga%.io", "^https?://gog%.com/click%.html", "^https?://[a-z0-9.%-]*%.gog%.com/click%.html", "^https?://login%.progressive%.com", "^https?://www%.sephora%.com/api/", "^https?://www%.contestgirl%.com", "^https?://agenciatributaria%.gob%.es", "^https?://[a-z0-9.%-]*%.agenciatributaria%.gob%.es", "^https?://login%.ingbank%.pl", "^ws%://zoom%.us", "^ws%://[a-z0-9.%-]*%.zoom%.us", "^wss%://zoom%.us", "^wss%://[a-z0-9.%-]*%.zoom%.us", "^https?://api%.bilibili%.com", "^https?://onet%.pl/[^%?]*%?.-utm_campaign%=.", "^https?://[a-z0-9.%-]*%.onet%.pl/[^%?]*%?.-utm_campaign%=.", "^https?://stripe%.com/[^%?][^%?]*.-referrer%=[^/%?%&]*", "^https?://stripe%.com/[^%?][^%?]*.-%&referrer%=[^/%?%&]*", "^https?://[a-z0-9.%-]*%.stripe%.com/[^%?][^%?]*.-referrer%=[^/%?%&]*", "^https?://[a-z0-9.%-]*%.stripe%.com/[^%?][^%?]*.-%&referrer%=[^/%?%&]*", "^https?://lichess%.org/login.-referrer%=.-", "^https?://lichess%.org/login.-%&referrer%=.-", "^https?://[a-z0-9.%-]*%.lichess%.org/login.-referrer%=.-", "^https?://[a-z0-9.%-]*%.lichess%.org/login.-%&referrer%=.-", "^https?://microsoft%.com/.-research/redirect", "^https?://[a-z0-9.%-]*%.microsoft%.com/.-research/redirect", "^https?://like.co/api/like/likebutton/[^%?][^%?]*.-referrer%=[^/%?%&]*", "^https?://like.co/api/like/likebutton/[^%?][^%?]*.-%&referrer%=[^/%?%&]*", "^https?://button.like.co/in/.-referrer%=[^/%?%&]*", "^https?://button.like.co/in/.-%&referrer%=[^/%?%&]*", "^https?://www%.mma%.go%.kr", "^https?://github%.com", "^https?://[a-z0-9.%-]*%.github%.com", "^https?://billiger%.de/.-mc%=", "^https?://[a-z0-9.%-]*%.billiger%.de/.-mc%=", "^https?://youtrack%.cloud", "^https?://[a-z0-9.%-]*%.youtrack%.cloud", "^https?://cu%.bankid%.com", "^https?://login%.aliexpress%.us", "^https?://ieeexplore%.ieee%.org", "^https?://sendgb%.com/upload.-utm_source%=", "^https?://sendgb%.com/upload/.-utm_source%=", "^https?://[a-z0-9.%-]*%.sendgb%.com/upload.-utm_source%=", "^https?://[a-z0-9.%-]*%.sendgb%.com/upload/.-utm_source%=", "^https?://firebaseappdistribution%.googleapis%.com/app%-binary%-downloads/projects.-utm_source%=", "^https?://firebaseappdistribution%.googleapis%.com/app%-binary%-downloads/projects/.-utm_source%=", "^https?://irs%.gov", "^https?://[a-z0-9.%-]*%.irs%.gov" },
		},
		{
			urls = { "^https?://youtube%.com", "^https?://youtu%.be", "^https?://[a-z0-9.%-]*%.youtube%.com", "^https?://[a-z0-9.%-]*%.youtu%.be" },
			keys = { "feature", "gclid", "is", "kw", "si", "pp" },
			except = { "^https?://youtube%.com/signin%?.-", "^https?://[a-z0-9.%-]*%.youtube%.com/signin%?.-" },
		},
		{
			urls = { "^https?://facebook%.com", "^https?://[a-z0-9.%-]*%.facebook%.com" },
			keys = { "hc_[a-z_%%%[%]0-9]*", "[a-z]*ref[a-z]*", "__tn__", "eid", "__xts__%[[%d]%]", "__xts__%[[%d]%%5d", "__xts__%%5b[%d]%]", "__xts__%%5b[%d]%%5d", "__cft__%[[%d]%]", "__cft__%[[%d]%%5d", "__cft__%%5b[%d]%]", "__cft__%%5b[%d]%%5d", "comment_tracking", "dti", "app", "video_source", "ftentidentifier", "pageid", "padding", "ls_ref", "action_history", "tracking", "referral_code", "referral_story_type", "eav", "sfnsn", "idorvanity", "wtsid", "rdc", "rdr", "paipv", "_nc_x", "_rdr", "mibextid" },
			except = { "^https?://facebook%.com/.-plugins/", "^https?://facebook%.com/.-ajax/", "^https?://[a-z0-9.%-]*%.facebook%.com/.-plugins/", "^https?://[a-z0-9.%-]*%.facebook%.com/.-ajax/", "^https?://facebook%.com/dialog/share", "^https?://facebook%.com/dialog/send", "^https?://[a-z0-9.%-]*%.facebook%.com/dialog/share", "^https?://[a-z0-9.%-]*%.facebook%.com/dialog/send", "^https?://facebook%.com/groups/member_bio/bio_dialog/", "^https?://[a-z0-9.%-]*%.facebook%.com/groups/member_bio/bio_dialog/", "^https?://facebook%.com/photo%.php%?", "^https?://[a-z0-9.%-]*%.facebook%.com/photo%.php%?", "^https?://facebook%.com/privacy/specific_audience_selector_dialog/", "^https?://[a-z0-9.%-]*%.facebook%.com/privacy/specific_audience_selector_dialog/", "^https?://facebook%.com/photo/download/", "^https?://[a-z0-9.%-]*%.facebook%.com/photo/download/" },
		},
		{
			urls = { "^https?://twitter.com", "^https?://[a-z0-9.%-]*%.twitter.com" },
			keys = { "src", "refsrc", "ref_src", "s", "cn", "ref_url", "t" },
			except = { "^https?://twitter.com/i/redirect" },
		},
		{
			urls = { "^https?://x.com", "^https?://[a-z0-9.%-]*%.x.com" },
			keys = { "src", "refsrc", "ref_src", "s", "cn", "ref_url", "t" },
			except = { "^https?://x.com/i/redirect" },
		},
		{
			urls = { "^https?://reddit.com", "^https?://[a-z0-9.%-]*%.reddit.com", "^https?://click%.redditmail%.com/.-url%=" },
			keys = { "%%24deep_link", "%$deep_link", "correlation_id", "ref_campaign", "ref_source", "%%243p", "rdt", "%$3p", "%%24original_url", "%$original_url", "_branch_match_id", "share_id" },
		},
		{
			urls = { "^https?://netflix.com", "^https?://[a-z0-9.%-]*%.netflix.com" },
			keys = { "trackid", "tctx", "jb[a-z]-" },
		},
		{
			urls = { "^https?://techcrunch%.com", "^https?://[a-z0-9.%-]*%.techcrunch%.com" },
			keys = { "ncid", "sr", "sr_share", "guccounter", "guce_referrer", "guce_referrer_sig" },
		},
		{
			urls = { "^https?://bing%.[a-z][a-z.]+", "^https?://[a-z0-9.%-]*%.bing%.[a-z][a-z.]+" },
			keys = { "cvid", "sk", "sp", "sc", "qs", "qp" },
			except = { "^https?://bing%.[a-z][a-z.]+/WS/redirect/", "^https?://[a-z0-9.%-]*%.bing%.[a-z][a-z.]+/WS/redirect/" },
		},
		{
			urls = { "^https?://tweakers%.net", "^https?://[a-z0-9.%-]*%.tweakers%.net" },
			keys = { "nb", "u" },
		},
		{
			urls = { "^https?://twitch%.com", "^https?://[a-z0-9.%-]*%.twitch%.com" },
			keys = { "tt_medium", "tt_content" },
		},
		{
			urls = { "^https?://vivaldi%.com", "^https?://[a-z0-9.%-]*%.vivaldi%.com" },
			keys = { "pk_campaign", "pk_kwd" },
		},
		{
			urls = { "^https?://indeed%.com", "^https?://[a-z0-9.%-]*%.indeed%.com" },
			keys = { "from", "alid", "[a-z]*tk" },
			except = { "^https?://indeed%.com/rc/clk", "^https?://[a-z0-9.%-]*%.indeed%.com/rc/clk" },
		},
		{
			urls = { "^https?://hh%.ru", "^https?://[a-z0-9.%-]*%.hh%.ru" },
			keys = { "vss", "t", "swnt", "grpos", "ptl", "stl", "exp", "plim" },
		},
		{
			urls = { "^https?://ebay%.[a-z][a-z.]+", "^https?://[a-z0-9.%-]*%.ebay%.[a-z][a-z.]+" },
			keys = { "_trkparms", "_trksid", "_from", "hash" },
		},
		{
			urls = { "^https?://cnet%.com", "^https?://[a-z0-9.%-]*%.cnet%.com" },
			keys = { "ftag" },
		},
		{
			urls = { "^https?://imdb%.com", "^https?://[a-z0-9.%-]*%.imdb%.com" },
			keys = { "ref_", "pf_rd_[a-z]*" },
		},
		{
			urls = { "^https?://walmart%.com", "^https?://[a-z0-9.%-]*%.walmart%.com" },
			keys = { "u1", "ath[a-z]*" },
		},
		{
			urls = { "^https?://net%-parade%.it", "^https?://[a-z0-9.%-]*%.net%-parade%.it" },
			keys = { "pl" },
		},
		{
			urls = { "^https?://prvnizpravy%.cz", "^https?://[a-z0-9.%-]*%.prvnizpravy%.cz" },
			keys = { "xid" },
		},
		{
			urls = { "^https?://youku%.com", "^https?://[a-z0-9.%-]*%.youku%.com" },
			keys = { "tpa" },
		},
		{
			urls = { "^https?://nytimes%.com", "^https?://[a-z0-9.%-]*%.nytimes%.com" },
			keys = { "smid" },
		},
		{
			urls = { "^https?://tchibo%.de", "^https?://[a-z0-9.%-]*%.tchibo%.de" },
			keys = { "wbdcd" },
		},
		{
			urls = { "^https?://steampowered%.com", "^https?://[a-z0-9.%-]*%.steampowered%.com" },
			keys = { "snr" },
		},
		{
			urls = { "https%://[a-z0-9%-%.]*%.shutterstock%.com" },
			keys = { "src" },
		},
		{
			urls = { "^https?://mozilla%.org", "^https?://[a-z0-9.%-]*%.mozilla%.org" },
			keys = { "src", "platform", "redirect_source" },
			except = { "^https?://mozilla.org/api", "^https?://[a-z0-9.%-]*%.mozilla.org/api" },
		},
		{
			urls = { "^https?://readdc%.com", "^https?://[a-z0-9.%-]*%.readdc%.com" },
			keys = { "ref" },
		},
		{
			urls = { "^https?://dailycodingproblem%.com", "^https?://[a-z0-9.%-]*%.dailycodingproblem%.com" },
			keys = { "email" },
		},
		{
			urls = { "^https?://github%.com", "^https?://[a-z0-9.%-]*%.github%.com" },
			keys = { "email_token", "email_source" },
		},
		{
			urls = { "^https?://aliexpress%.[a-z][a-z.]+", "^https?://[a-z0-9.%-]*%.aliexpress%.[a-z][a-z.]+" },
			keys = { "ws_ab_test", "btsid", "algo_expid", "algo_pvid", "gps%-id", "scm[_a-z%-]*", "cv", "af", "mall_affr", "sk", "dp", "terminal_id", "aff_request_id" },
		},
		{
			urls = { "^https?://mozillazine%.org", "^https?://[a-z0-9.%-]*%.mozillazine%.org" },
			keys = { "sid" },
		},
		{
			urls = { "^https?://9gag%.com", "^https?://[a-z0-9.%-]*%.9gag%.com" },
			keys = { "ref" },
			except = { "^https?://comment%-cdn%.9gag%.com/.-comment%-list.json%?" },
		},
		{
			urls = { "^https?://giphy%.com", "^https?://[a-z0-9.%-]*%.giphy%.com" },
			keys = { "ref" },
		},
		{
			urls = { "^https?://woot%.com", "^https?://[a-z0-9.%-]*%.woot%.com" },
			keys = { "ref", "ref_" },
		},
		{
			urls = { "^https?://vitamix%.com", "^https?://[a-z0-9.%-]*%.vitamix%.com" },
			keys = { "_requestid", "cid", "dl", "di", "sd", "bi" },
		},
		{
			urls = { "^https?://nypost%.com", "^https?://[a-z0-9.%-]*%.nypost%.com" },
			keys = { "__twitter_impression" },
		},
		{
			urls = { "^https?://ozon%.ru", "^https?://[a-z0-9.%-]*%.ozon%.ru" },
			keys = { "partner" },
		},
		{
			urls = { "^https?://norml%.org", "^https?://[a-z0-9.%-]*%.norml%.org" },
			keys = { "link_id", "can_id", "source", "email_referrer", "email_subject" },
		},
		{
			urls = { "^https?://linkedin%.com", "^https?://[a-z0-9.%-]*%.linkedin%.com" },
			keys = { "refid", "trk", "li[a-z][a-z]", "trackingid" },
			except = { "^https?://linkedin%.com/flagship%-web/jobs/search%-results/", "^https?://[a-z0-9.%-]*%.linkedin%.com/flagship%-web/jobs/search%-results/" },
		},
		{
			urls = { "^https?://linkedin%.com/learning", "^https?://[a-z0-9.%-]*%.linkedin%.com/learning" },
			keys = { "u" },
		},
		{
			urls = { "^https?://spiegel%.de", "^https?://[a-z0-9.%-]*%.spiegel%.de" },
			keys = { "b" },
		},
		{
			urls = { "^https?://instagram%.com", "^https?://[a-z0-9.%-]*%.instagram%.com" },
			keys = { "igshid", "igsh" },
		},
		{
			urls = { "^https?://boredpanda%.com", "^https?://[a-z0-9.%-]*%.boredpanda%.com" },
			keys = { "h" },
		},
		{
			urls = { "^https?://bahn%.de", "^https?://[a-z0-9.%-]*%.bahn%.de" },
			keys = { "dbkanal_[0-9][0-9][0-9]" },
		},
		{
			urls = { "^https?://disq%.us", "^https?://[a-z0-9.%-]*%.disq%.us" },
			keys = { "cuid" },
		},
		{
			urls = { "^https?://moosejaw%.com", "^https?://[a-z0-9.%-]*%.moosejaw%.com" },
			keys = { "cm_lm", "cm_mmc", "webuserid", "spmailingid", "spuserid", "spjobid", "spreportid" },
		},
		{
			urls = { "^https?://80000hours%.org", "^https?://[a-z0-9.%-]*%.80000hours%.org" },
			keys = { "int_campaign" },
		},
		{
			urls = { "^https?://spotify%.com", "^https?://[a-z0-9.%-]*%.spotify%.com" },
			keys = { "si" },
		},
		{
			urls = { "^https?://yandex%.[a-z][a-z.]+", "^https?://ya%.ru", "^https?://[a-z0-9.%-]*%.yandex%.[a-z][a-z.]+", "^https?://[a-z0-9.%-]*%.ya%.ru" },
			keys = { "lr", "redircnt" },
		},
		{
			urls = { "^https?://healio%.com", "^https?://[a-z0-9.%-]*%.healio%.com" },
			keys = { "ecp", "m_bt" },
		},
		{
			urls = { "^https?://zoho%.com", "^https?://[a-z0-9.%-]*%.zoho%.com" },
			keys = { "iref" },
		},
		{
			urls = { "^https?://snapchat%.com", "^https?://[a-z0-9.%-]*%.snapchat%.com" },
			keys = { "sc_referrer", "sc_ua" },
		},
		{
			urls = { "^https?://medium%.com", "^https?://[a-z0-9.%-]*%.medium%.com" },
			keys = { "source" },
		},
		{
			urls = { "^https?://swp%.de", "^https?://[a-z0-9.%-]*%.swp%.de" },
			keys = { "source" },
		},
		{
			urls = { "^https?://wps%.com", "^https?://[a-z0-9.%-]*%.wps%.com" },
			keys = { "from" },
		},
		{
			urls = { "^https?://firefox%.com", "^https?://accounts%.firefox%.com" },
			keys = { "entrypoint", "form_type" },
		},
		{
			urls = { "^https?://mozilla%.org", "^https?://support%.mozilla%.org" },
			keys = { "as" },
		},
		{
			urls = { "^https?://kevinroebert%.gitlab%.io/ClearUrls/void/index%.html" },
			keys = { "test" },
		},
		{
			urls = { "^https?://test%.clearurls%.xyz/void/index%.html" },
			keys = { "test" },
		},
		{
			urls = { "^https?://diepresse%.com", "^https?://[a-z0-9.%-]*%.diepresse%.com" },
			keys = { "from", "xtor", "xt_at" },
		},
		{
			urls = { "^https?://newsletter%.lidl%.[a-z][a-z.]+" },
			keys = { "x" },
		},
		{
			urls = { "^https?://allegro%.pl", "^https?://[a-z0-9.%-]*%.allegro%.pl" },
			keys = { "reco_id", "sid" },
		},
		{
			urls = { "^https?://backcountry%.com", "^https?://[a-z0-9.%-]*%.backcountry%.com" },
			keys = { "cmp_sku", "mer", "mr%:trackingcode", "mr%:device", "mr%:adtype", "iv_", "cmp_id", "k_clickid", "rmatt", "int_id", "ti", "fl" },
		},
		{
			urls = { "^https?://meetup%.com", "^https?://[a-z0-9.%-]*%.meetup%.com" },
			keys = { "rv", "_xtd" },
		},
		{
			urls = { "^https?://apple%.com", "^https?://[a-z0-9.%-]*%.apple%.com" },
			keys = { "app", "ign%-itsc[a-z][a-z]*" },
		},
		{
			urls = { "^https?://newyorker%.com", "^https?://[a-z0-9.%-]*%.newyorker%.com" },
			keys = { "source", "bxid", "cndid", "esrc", "mbid" },
		},
		{
			urls = { "^https?://gog%.com", "^https?://[a-z0-9.%-]*%.gog%.com" },
			keys = { "track_click", "link_id" },
		},
		{
			urls = { "^https?://theguardian%.com", "^https?://[a-z0-9.%-]*%.theguardian%.com" },
			keys = { "cmp" },
		},
		{
			urls = { "^https?://taobao%.com", "^https?://[a-z0-9.%-]*%.taobao%.com" },
			keys = { "price", "sourcetype", "suid", "ut_sk", "un", "share_crt_v", "sp_tk", "cpp", "shareurl", "short_name", "app", "scm[_a-z%-]*", "pvid", "algo_expid", "algo_pvid", "ns", "abbucket", "ali_refid", "ali_trackid", "acm", "utparam", "pos", "abtest", "trackinfo", "utkn", "scene", "mytmenu", "turing_bucket", "lygclk", "impid", "bfttag", "bftrwd", "spm", "_u" },
		},
		{
			urls = { "^https?://tmall%.com", "^https?://[a-z0-9.%-]*%.tmall%.com" },
			keys = { "price", "sourcetype", "suid", "ut_sk", "un", "share_crt_v", "sp_tk", "cpp", "shareurl", "short_name", "app", "scm[_a-z%-]*", "pvid", "algo_expid", "algo_pvid", "ns", "abbucket", "ali_refid", "ali_trackid", "acm", "utparam", "pos", "abtest", "trackinfo", "user_number_id", "utkn", "scene", "mytmenu", "turing_bucket", "lygclk", "impid", "bfttag", "bftrwd", "activity_id" },
		},
		{
			urls = { "^https?://tb%.cn", "^https?://[a-z0-9.%-]*%.tb%.cn" },
			keys = { "sm" },
		},
		{
			urls = { "^https?://bilibili%.com", "^https?://[a-z0-9.%-]*%.bilibili%.com" },
			keys = { "callback", "spm_id_from", "from_source", "from", "seid", "mid", "share_source", "msource", "refer_from", "share_from", "share_medium", "share_plat", "share_tag", "share_session_id", "timestamp", "unique_k", "vd_source", "plat_id", "buvid", "is_story_h5", "up_id" },
			except = { "^https?://api%.bilibili%.com", "^https?://space%.bilibili%.com" },
		},
		{
			urls = { "^https?://space%.bilibili%.com" },
			keys = { "spm_id_from" },
		},
		{
			urls = { "^https?://m%.bilibili%.com" },
			keys = { "bbid", "ts" },
		},
		{
			urls = { "^https?://live%.bilibili%.com" },
			keys = { "visit_id", "session_id", "broadcast_type", "is_room_feed" },
		},
		{
			urls = { "^https?://marketscreener%.com", "^https?://[a-z0-9.%-]*%.marketscreener%.com" },
			keys = { "type_recherche", "mots", "noredirect", "rewritelast", "lien", "acomposeinputsearch", "type_recherche_forum", "add_mots", "countview" },
			except = { "^https?://marketscreener%.com/search/%?", "^https?://[a-z0-9.%-]*%.marketscreener%.com/search/%?" },
		},
		{
			urls = { "^https?://marketscreener%.com/search/%?", "^https?://[a-z0-9.%-]*%.marketscreener%.com/search/%?" },
			keys = { "type_recherche", "noredirect", "rewritelast", "lien", "acomposeinputsearch", "type_recherche_forum", "countview" },
		},
		{
			urls = { "^https?://bestbuy%.com", "^https?://[a-z0-9.%-]*%.bestbuy%.com" },
			keys = { "irclickid", "irgwc", "loc", "acampid", "mpid", "intl" },
		},
		{
			urls = { "^https?://tiktok%.com", "^https?://[a-z0-9.%-]*%.tiktok%.com" },
			keys = { "u_code", "preview_pb", "_d", "_t", "_r", "timestamp", "user_id", "share_app_name", "share_iid", "source" },
		},
		{
			urls = { "^https?://xiaohongshu%.com", "^https?://[a-z0-9.%-]*%.xiaohongshu%.com" },
			keys = { "xhsshare", "author_share", "type", "xsec_source", "share_from_user_hidden", "app_version", "ignoreengage", "app_platform", "apptime", "appuid", "shareredid", "share_id", "exsource", "verifyuuid", "verifytype", "verifybiz" },
			except = { "^https?://edith%.xiaohongshu%.com/api/sns/web/v1/user/hover_card" },
		},
		{
			urls = { "^https?://autoplus%.fr", "^https?://[a-z0-9.%-]*%.autoplus%.fr" },
			keys = { "idprob", "hash", "sending_id", "site_id", "dr_tracker" },
		},
		{
			urls = { "^https?://bigfishgames%.com", "^https?://[a-z0-9.%-]*%.bigfishgames%.com" },
			keys = { "pc", "npc", "npv[0-9][0-9]*", "npi" },
			raw = { "%?pc$" },
		},
		{
			urls = { "^https?://cafepedagogique%.net", "^https?://[a-z0-9.%-]*%.cafepedagogique%.net" },
			keys = { "actid", "actcampaigntype", "actsource" },
		},
		{
			urls = { "^https?://bloculus%.com", "^https?://[a-z0-9.%-]*%.bloculus%.com" },
			keys = { "tl_[a-z_][a-z_]*" },
		},
		{
			urls = { "^https?://zillow%.com", "^https?://[a-z0-9.%-]*%.zillow%.com" },
			keys = { "rtoken" },
		},
		{
			urls = { "^https?://realtor%.com", "^https?://[a-z0-9.%-]*%.realtor%.com" },
			keys = { "ex", "identityid", "mid", "rid" },
		},
		{
			urls = { "^https?://redfin%.com", "^https?://[a-z0-9.%-]*%.redfin%.com" },
			keys = { "riftinfo" },
		},
		{
			urls = { "^https?://epicgames%.com", "^https?://[a-z0-9.%-]*%.epicgames%.com" },
			keys = { "epic_affiliate", "epic_gameid" },
		},
		{
			urls = { "^https?://onet%.pl", "^https?://[a-z0-9.%-]*%.onet%.pl" },
			keys = { "srcc", "utm_v", "utm_medium", "utm_source" },
		},
		{
			urls = { "^https?://allrecipes%.com", "^https?://[a-z0-9.%-]*%.allrecipes%.com" },
			keys = { "internalsource", "referringid", "referringcontenttype", "clickid" },
		},
		{
			urls = { "^https?://europe1%.fr", "^https?://[a-z0-9.%-]*%.europe1%.fr" },
			keys = { "xtor" },
		},
		{
			urls = { "^https?://argos%.co%.uk", "^https?://[a-z0-9.%-]*%.argos%.co%.uk" },
			keys = { "istcompanyid", "istfeedid", "istitemid", "istbid", "clickorigin" },
		},
		{
			urls = { "^https?://thunderbird%.net", "^https?://[a-z0-9.%-]*%.thunderbird%.net" },
			keys = { "src" },
		},
		{
			urls = { "^https?://cnbc%.com", "^https?://[a-z0-9.%-]*%.cnbc%.com" },
			keys = { "__source" },
		},
		{
			urls = { "^https?://roblox%.com", "^https?://[a-z0-9.%-]*%.roblox%.com" },
			keys = { "refpageid" },
		},
		{
			urls = { "^https?://cell%.com", "^https?://[a-z0-9.%-]*%.cell%.com" },
			keys = { "_returnurl" },
		},
		{
			urls = { "^https?://academic%.oup%.com" },
			keys = { "redirectedfrom" },
		},
		{
			urls = { "^https?://agata88%.com", "^https?://[a-z0-9.%-]*%.agata88%.com" },
			keys = { "source" },
		},
		{
			urls = { "^https?://hs%.fi", "^https?://[a-z0-9.%-]*%.hs%.fi" },
			keys = { "share" },
		},
		{
			urls = { "^https?://yle%.fi", "^https?://[a-z0-9.%-]*%.yle%.fi" },
			keys = { "origin" },
		},
		{
			urls = { "^https?://flipkart%.com", "^https?://[a-z0-9.%-]*%.flipkart%.com" },
			keys = { "otracker", "otracker.", "ssid", "[cilp]id", "marketplace", "store", "srno", "ppn", "ppt", "fm", "collection%-tab%-name", "sattr%[%]", "p%[%]", "st", "qh", "hpid", "ctx", "nnc" },
		},
		{
			urls = { "^https?://idealo%.de", "^https?://[a-z0-9.%-]*%.idealo%.de" },
			keys = { "sid", "src", "siteid", "lcb", "leadouturl", "offerlistid", "osid", "cancelurl", "disc" },
		},
		{
			urls = { "^https?://teletrader%.com", "^https?://[a-z0-9.%-]*%.teletrader%.com" },
			keys = { "internal" },
		},
		{
			urls = { "^https?://deeplearning%.ai", "^https?://[a-z0-9.%-]*%.deeplearning%.ai" },
			keys = { "ecid", "_hsmi", "_hsenc" },
		},
		{
			urls = { "^https?://gamespot%.com", "^https?://[a-z0-9.%-]*%.gamespot%.com" },
			keys = { "posttype", "servicetype", "ftag", "uniqueid", "thetime" },
		},
		{
			urls = { "^https?://tokopedia%.com", "^https?://[a-z0-9.%-]*%.tokopedia%.com" },
			keys = { "src", "trkid", "whid" },
		},
		{
			urls = { "^https?://wkorea%.com", "^https?://[a-z0-9.%-]*%.wkorea%.com" },
			keys = { "ddw", "ds_ch" },
		},
		{
			urls = { "^https?://eonline%.com", "^https?://[a-z0-9.%-]*%.eonline%.com" },
			keys = { "source", "medium", "content" },
		},
		{
			urls = { "^https?://reuters%.com", "^https?://[a-z0-9.%-]*%.reuters%.com" },
			keys = { "taid" },
		},
		{
			urls = { "^https?://change%.org", "^https?://[a-z0-9.%-]*%.change%.org" },
			keys = { "source_location", "psf_variant", "share_intent" },
		},
		{
			urls = { "^https?://ceneo%.pl", "^https?://[a-z0-9.%-]*%.ceneo%.pl" },
			keys = { "tag" },
		},
		{
			urls = { "^https?://wired%.com", "^https?://[a-z0-9.%-]*%.wired%.com" },
			keys = { "intcid" },
		},
		{
			urls = { "^https?://arms%-retcode%.aliyuncs%.com" },
			keys = { "pid", "uid", "tag", "release", "environment", "sample", "behavior", "enablespa", "enablelinktrace", "page", "begin", "c2", "c3", "success", "code", "msg", "api", "traceid", "pv_id", "flag", "sr", "vp", "ct", "_v", "sampling", "dl", "post_res" },
		},
		{
			urls = { "^https?://nikkei%.com", "^https?://nikkei%.co%.jp", "^https?://[a-z0-9.%-]*%.nikkei%.com", "^https?://[a-z0-9.%-]*%.nikkei%.co%.jp" },
			keys = { "adid", "i_cid", "n_cid", "waad" },
		},
		{
			urls = { "^https?://weibo%.cn", "^https?://weibo%.com", "^https?://[a-z0-9.%-]*%.weibo%.cn", "^https?://[a-z0-9.%-]*%.weibo%.com" },
			keys = { "weibo_id", "dt_dapp" },
		},
		{
			urls = { "^https?://fiverr%.com", "^https?://[a-z0-9.%-]*%.fiverr%.com" },
			keys = { "context_referrer", "source", "ref_ctx_id", "funnel" },
		},
		{
			urls = { "^https?://etsy%.com", "^https?://[a-z0-9.%-]*%.etsy%.com" },
			keys = { "click_key", "click_sum", "organic_search_click" },
		},
		{
			urls = { "^https?://magento%.com", "^https?://[a-z0-9.%-]*%.magento%.com" },
			keys = { "itm_campaign", "itm_medium", "itm_source", "itm_term" },
		},
		{
			urls = { "^https?://novinky%.cz", "^https?://[a-z0-9.%-]*%.novinky%.cz" },
			keys = { "dop_ab_variant", "dop_source_zone_name", "dop_req_id", "dop_id", "source", "seq_no" },
		},
		{
			urls = { "^https?://aktualne%.cz", "^https?://[a-z0-9.%-]*%.aktualne%.cz" },
			keys = { "dop_ab_variant", "dop_source_zone_name", "dop_req_id", "dop_id" },
		},
		{
			urls = { "^https?://seznamzpravy%.cz", "^https?://[a-z0-9.%-]*%.seznamzpravy%.cz" },
			keys = { "dop_ab_variant", "dop_source_zone_name", "dop_req_id", "dop_id", "source", "seq_no" },
		},
		{
			urls = { "^https?://billiger%.de", "^https?://[a-z0-9.%-]*%.billiger%.de" },
			keys = { "log", "p" },
		},
		{
			urls = { "^https?://respekt%.cz", "^https?://[a-z0-9.%-]*%.respekt%.cz" },
			keys = { "sznclid", "dop_ab_variant", "dop_source_zone_name", "dop_req_id", "dop_id" },
		},
		{
			urls = { "^https?://faei%.cz", "^https?://[a-z0-9.%-]*%.faei%.cz" },
			keys = { "sznclid", "dop_ab_variant", "dop_source_zone_name", "dop_req_id", "dop_id" },
		},
		{
			urls = { "^https?://iprima%.cz", "^https?://[a-z0-9.%-]*%.iprima%.cz" },
			keys = { "sznclid", "dop_ab_variant", "dop_source_zone_name", "dop_req_id", "dop_id" },
		},
		{
			urls = { "^https?://nova%.cz", "^https?://[a-z0-9.%-]*%.nova%.cz" },
			keys = { "sznclid", "dop_ab_variant", "dop_source_zone_name", "dop_req_id", "dop_id" },
		},
		{
			urls = { "^https?://mercadoli[bv]re%.com", "^https?://[a-z0-9.%-]*%.mercadoli[bv]re%.com" },
			keys = { "deal_id", "l", "s", "t", "v", "pdp_filters", "position", "search_layout", "tracking_id", "type", "c_[_a-za-z][_a-za-z]*", "me%.[_a-za-z][_a-za-z]*", "reco_[_a-za-z][_a-za-z]*", "ad_click_id" },
		},
		{
			urls = { "^https?://quizlet%.com", "^https?://[a-z0-9.%-]*%.quizlet%.com" },
			keys = { "funneluuid" },
		},
		{
			urls = { "^https?://bbc%.com", "^https?://[a-z0-9.%-]*%.bbc%.com" },
			keys = { "xtor", "at_[a-z_][a-z_]*" },
		},
		{
			urls = { "^https?://airbnb%.com", "^https?://airbnb%.ae", "^https?://airbnb%.ca", "^https?://airbnb%.co%.in", "^https?://airbnb%.co%.nz", "^https?://airbnb%.co%.uk", "^https?://airbnb%.co%.za", "^https?://airbnb%.com%.au", "^https?://airbnb%.com%.mt", "^https?://airbnb%.com%.sg", "^https?://airbnb%.de", "^https?://airbnb%.gy", "^https?://airbnb%.ie", "^https?://[a-z0-9.%-]*%.airbnb%.com", "^https?://[a-z0-9.%-]*%.airbnb%.ae", "^https?://[a-z0-9.%-]*%.airbnb%.ca", "^https?://[a-z0-9.%-]*%.airbnb%.co%.in", "^https?://[a-z0-9.%-]*%.airbnb%.co%.nz", "^https?://[a-z0-9.%-]*%.airbnb%.co%.uk", "^https?://[a-z0-9.%-]*%.airbnb%.co%.za", "^https?://[a-z0-9.%-]*%.airbnb%.com%.au", "^https?://[a-z0-9.%-]*%.airbnb%.com%.mt", "^https?://[a-z0-9.%-]*%.airbnb%.com%.sg", "^https?://[a-z0-9.%-]*%.airbnb%.de", "^https?://[a-z0-9.%-]*%.airbnb%.gy", "^https?://[a-z0-9.%-]*%.airbnb%.ie" },
			keys = { "federated_search_id", "search_type", "source", "source_impression_id" },
		},
		{
			urls = { "^https?://kahoot%.it", "^https?://[a-z0-9.%-]*%.kahoot%.it" },
			keys = { "refer_method" },
		},
		{
			urls = { "^https?://goodreads%.com", "^https?://[a-z0-9.%-]*%.goodreads%.com" },
			keys = { "from_search", "from_srp", "qid", "rank", "ac" },
		},
		{
			urls = { "^https?://sohu%.com", "^https?://[a-z0-9.%-]*%.sohu%.com" },
			keys = { "pvid", "scm" },
		},
		{
			urls = { "^https?://shopee%.com", "^https?://shopee%.co%.th", "^https?://shopee%.tw", "^https?://[a-z0-9.%-]*%.shopee%.com", "^https?://[a-z0-9.%-]*%.shopee%.co%.th", "^https?://[a-z0-9.%-]*%.shopee%.tw" },
			keys = { "publish_id", "sp_atk", "xptdk" },
		},
		{
			urls = { "^https?://lazada%.com", "^https?://lazada%.co%.th", "^https?://lazada%.co%.id", "^https?://lazada%.com%.my", "^https?://lazada%.com%.ph", "^https?://lazada%.sg", "^https?://lazada%.vn", "^https?://[a-z0-9.%-]*%.lazada%.com", "^https?://[a-z0-9.%-]*%.lazada%.co%.th", "^https?://[a-z0-9.%-]*%.lazada%.co%.id", "^https?://[a-z0-9.%-]*%.lazada%.com%.my", "^https?://[a-z0-9.%-]*%.lazada%.com%.ph", "^https?://[a-z0-9.%-]*%.lazada%.sg", "^https?://[a-z0-9.%-]*%.lazada%.vn" },
			keys = { "clicktrackinfo", "abid", "pvid", "ad_src", "spm", "src", "from", "scm", "pa", "pid_pvid", "did", "mp", "cid", "impsrc", "pos" },
		},
		{
			urls = { "^https?://pantip%.com", "^https?://[a-z0-9.%-]*%.pantip%.com" },
			raw = { "%#lead.*" },
		},
		{
			urls = { "^https?://office%-partner%.de", "^https?://[a-z0-9.%-]*%.office%-partner%.de" },
			keys = { "spartner", "campaign" },
		},
		{
			urls = { "^https?://thetimes%.co%.uk", "^https?://[a-z0-9.%-]*%.thetimes%.co%.uk" },
			keys = { "sharetoken" },
		},
		{
			urls = { "^https?://metro%.co%.uk", "^https?://[a-z0-9.%-]*%.metro%.co%.uk" },
			keys = { "ito" },
		},
		{
			urls = { "^https?://forbes%.com", "^https?://[a-z0-9.%-]*%.forbes%.com" },
			keys = { "sh" },
		},
		{
			urls = { "^https?://nordwolle%.com", "^https?://[a-z0-9.%-]*%.nordwolle%.com" },
			keys = { "_sc", "_sid", "_ss" },
		},
	},
}
