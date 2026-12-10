(() => {
  // messages.ts
  async function ask(request) {
    return await browser.runtime.sendMessage({ logic: request });
  }
  var defaultSettings = {
    showBanner: true,
    instantOpen: false,
    urlScheme: "astral",
    enableInvites: true,
    enableUsers: true,
    enableChannels: true,
    enableFavorites: true
  };

  // content.ts
  var LOGIN_STORAGE_KEY = "browserLogin";
  var RETURN_FALLBACK_DELAY = 1500;
  var LINK_SCAN_DELAY = 50;
  var browserLogin = null;
  var discordPage = false;
  var tokenReaderInjected = false;
  var tokenReaderNonce = null;
  var loginCallback = null;
  var loginStatus = null;
  var loginStatusAction = null;
  var loginStatusDismissed = false;
  function reportStage(stage) {
    browser.runtime.sendMessage({ browserLoginStage: stage }).catch(() => {
      return;
    });
  }
  function saveLogin() {
    if (browserLogin)
      window.sessionStorage.setItem(LOGIN_STORAGE_KEY, JSON.stringify(browserLogin));
  }
  function clearLogin() {
    window.sessionStorage.removeItem(LOGIN_STORAGE_KEY);
    browserLogin = null;
  }
  async function restoreLogin() {
    const stored = window.sessionStorage.getItem(LOGIN_STORAGE_KEY);
    if (!stored)
      return;
    browserLogin = await ask({ op: "restore_login", stored, now: Date.now() });
    if (!browserLogin)
      window.sessionStorage.removeItem(LOGIN_STORAGE_KEY);
  }
  async function expireLogin() {
    if (!browserLogin)
      return;
    const { state, createdAt } = browserLogin;
    const delay = await ask({ op: "login_remaining", created_at: createdAt, now: Date.now() });
    setTimeout(() => {
      if (browserLogin?.state !== state)
        return;
      clearLogin();
      loginCallback = null;
      setLoginStatus("Sign-in timed out. Start passkey sign-in again.");
    }, delay);
  }
  function injectTokenReader() {
    if (!browserLogin || tokenReaderInjected || !discordPage)
      return;
    tokenReaderInjected = true;
    tokenReaderNonce = crypto.randomUUID();
    const script = document.createElement("script");
    script.src = `${browser.runtime.getURL("page-token.js")}?nonce=${encodeURIComponent(tokenReaderNonce)}`;
    script.addEventListener("load", () => {
      reportStage("reader-loaded");
      script.remove();
    }, { once: true });
    script.addEventListener("error", () => {
      reportStage("reader-failed");
      tokenReaderInjected = false;
      tokenReaderNonce = null;
      script.remove();
    }, { once: true });
    document.documentElement.appendChild(script);
  }
  function styled(tag, style) {
    const element = document.createElement(tag);
    Object.assign(element.style, style);
    return element;
  }
  function statusPanel() {
    const existing = document.getElementById("browserLoginStatus");
    if (existing instanceof HTMLDivElement)
      return existing;
    const panel = styled("div", {
      background: "#111214",
      border: "1px solid #5865f2",
      borderRadius: "12px",
      boxShadow: "0 8px 28px rgba(0, 0, 0, 0.35)",
      color: "#ffffff",
      fontFamily: "-apple-system, BlinkMacSystemFont, sans-serif",
      fontSize: "15px",
      left: "16px",
      padding: "14px 16px",
      position: "fixed",
      right: "16px",
      textAlign: "center",
      top: "16px",
      zIndex: "2147483647"
    });
    panel.id = "browserLoginStatus";
    document.body.appendChild(panel);
    return panel;
  }
  function renderLoginStatus() {
    if (!loginStatus || loginStatusDismissed || !document.body)
      return;
    const panel = statusPanel();
    panel.textContent = "";
    const dismiss = styled("button", {
      background: "transparent",
      border: "0",
      color: "#b5bac1",
      fontSize: "22px",
      lineHeight: "1",
      padding: "0",
      position: "absolute",
      right: "10px",
      top: "8px"
    });
    dismiss.textContent = "×";
    dismiss.addEventListener("click", () => {
      loginStatusDismissed = true;
      panel.remove();
    });
    panel.appendChild(dismiss);
    const message = document.createElement("div");
    message.textContent = loginStatus;
    panel.appendChild(message);
    const action = loginStatusAction;
    if (!action)
      return;
    const button = styled("button", {
      background: "#5865f2",
      border: "0",
      borderRadius: "6px",
      color: "#ffffff",
      fontSize: "13px",
      fontWeight: "700",
      marginTop: "10px",
      padding: "9px 14px"
    });
    button.textContent = "RETURN TO ASTRAL";
    button.addEventListener("click", (event) => {
      event.preventDefault();
      action();
    });
    panel.appendChild(button);
  }
  function setLoginStatus(message, action = null) {
    loginStatus = message;
    loginStatusAction = action;
    renderLoginStatus();
  }
  function openLoginCallback() {
    if (loginCallback)
      window.location.assign(loginCallback);
  }
  async function handleHandoff(token, key) {
    if (!browserLogin || browserLogin.returning)
      return;
    const callback = await ask({ op: "handoff", token, key });
    if (!callback || !browserLogin || browserLogin.returning)
      return;
    browserLogin.returning = true;
    window.addEventListener("pagehide", clearLogin, { once: true });
    loginCallback = callback;
    setLoginStatus("Returning to astral…", openLoginCallback);
    openLoginCallback();
    setTimeout(() => {
      if (browserLogin && loginCallback) {
        browserLogin.returning = false;
        setLoginStatus("Login is ready. Tap below to return to astral.", openLoginCallback);
      }
    }, RETURN_FALLBACK_DELAY);
  }
  window.addEventListener("message", (event) => {
    if (event.origin !== window.location.origin || !discordPage)
      return;
    const data = event.data;
    if (!data || data.browserLoginNonce !== tokenReaderNonce)
      return;
    const stage = data.browserLoginStage;
    if (typeof stage === "string") {
      reportStage(stage);
      if (stage === "handoff-failed")
        setLoginStatus("Could not prepare the astral login handoff. Retrying…");
    }
    const token = data.browserLoginHandoffToken;
    const key = data.browserLoginHandoffKey;
    if (typeof token === "string" && typeof key === "string")
      handleHandoff(token, key);
  });
  async function captureLogin() {
    browserLogin = await ask({ op: "capture_login", hash: window.location.hash, now: Date.now() });
    if (!browserLogin)
      return;
    loginStatusDismissed = false;
    reportStage("handoff-captured");
    saveLogin();
    history.replaceState(null, "", `${window.location.pathname}${window.location.search}`);
  }
  function showBanner(open) {
    if (document.getElementById("astralBanner") || !document.body)
      return;
    const meta = document.createElement("meta");
    meta.name = "theme-color";
    meta.content = "#0f0e12";
    document.head.appendChild(meta);
    document.body.style.marginTop = "48px";
    document.body.insertAdjacentHTML("afterbegin", `
		<div id="astralBanner">
			<div class="brand-wrapper">
				<div class="brand-mark" aria-hidden="true">✦</div>
				<div class="text-wrapper">
					<div class="title">astral</div>
					<div class="subtitle">Open in the Discord app</div>
				</div>
			</div>
			<button class="openInAstralButton">OPEN</button>
		</div>
	`);
    document.querySelector("#astralBanner .openInAstralButton")?.addEventListener("click", (event) => {
      event.preventDefault();
      window.location.href = open;
    });
  }
  async function checkUrl() {
    if (!document.body) {
      setTimeout(checkUrl, 10);
      return;
    }
    renderLoginStatus();
    const action = await ask({ op: "page", url: window.location.href, signing_in: browserLogin !== null });
    if (!action.open)
      return;
    if (action.redirect)
      window.location.href = action.open;
    if (action.banner)
      showBanner(action.open);
  }
  var handledLinks = new WeakSet;
  var linksScheduled = false;
  async function handleLinks() {
    const anchors = [...document.querySelectorAll("a")].filter((anchor) => anchor.href && !handledLinks.has(anchor));
    if (anchors.length === 0)
      return;
    anchors.forEach((anchor) => handledLinks.add(anchor));
    const opens = await ask({ op: "links", urls: anchors.map((anchor) => anchor.href) });
    anchors.forEach((anchor, index) => {
      const open = opens[index];
      if (!open)
        return;
      anchor.addEventListener("click", (event) => {
        event.preventDefault();
        window.location.href = open;
      });
    });
  }
  function watchUrl() {
    let lastUrl = location.href;
    new MutationObserver(() => {
      if (location.href === lastUrl)
        return;
      lastUrl = location.href;
      checkUrl();
    }).observe(document, { subtree: true, childList: true });
  }
  function scheduleLinks() {
    if (linksScheduled)
      return;
    linksScheduled = true;
    setTimeout(() => {
      linksScheduled = false;
      handleLinks();
    }, LINK_SCAN_DELAY);
  }
  function watchLinks() {
    document.addEventListener("readystatechange", () => {
      if (document.readyState === "complete")
        scheduleLinks();
    });
    new MutationObserver(() => {
      if (document.readyState === "complete")
        scheduleLinks();
    }).observe(document.documentElement, { childList: true, subtree: true });
    if (document.readyState === "complete")
      scheduleLinks();
  }
  async function start() {
    watchUrl();
    watchLinks();
    discordPage = await ask({ op: "discord_page", url: window.location.href });
    await captureLogin();
    if (!browserLogin)
      await restoreLogin();
    if (browserLogin) {
      expireLogin();
      setLoginStatus("Waiting for the Discord sign-in…");
      injectTokenReader();
    }
    await checkUrl();
  }
  start();
})();
