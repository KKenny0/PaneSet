from playwright.sync_api import Browser, Page, Playwright

CHANNELS = ("msedge", "chrome", "chromium", "webkit")


def launch(runtime: Playwright, channel: str | None) -> Browser:
    if channel == "webkit":
        return runtime.webkit.launch(headless=True)
    return runtime.chromium.launch(
        channel=channel,
        headless=True,
        args=[
            "--disable-background-networking",
            "--disable-sync",
            "--disable-default-apps",
            "--no-first-run",
            "--disable-extensions",
            "--disable-component-update",
            "--no-pings",
            "--disable-lcd-text",
            "--font-render-hinting=none",
        ],
    )


def local_page(browser: Browser, **options) -> Page:
    webkit = browser.browser_type.name == "webkit"
    page = browser.new_page(offline=not webkit, **options)
    if webkit:
        # WebKit 的离线模拟会阻断 file:// 导航。
        page.route("http://**/*", lambda route: route.abort())
        page.route("https://**/*", lambda route: route.abort())
    return page
