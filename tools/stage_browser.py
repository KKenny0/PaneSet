from playwright.sync_api import sync_playwright
from stage_loopback import setup_loopback


def verify_window(root, app, page, wait, panel):
    port_file = root / app / "DevToolsActivePort"
    wait(port_file.exists)
    port = int(port_file.read_text().splitlines()[0])
    with sync_playwright() as playwright:
        browser = playwright.chromium.connect_over_cdp(
            f"http://127.0.0.1:{port}", timeout=5000
        )
        tab = next(
            p for c in browser.contexts for p in c.pages if p.url == page.as_uri()
        )
        tab.bring_to_front()
        setup_loopback(tab)
        tab.evaluate(
            """panel => {
            window.shareResult = null;
            document.onclick = async () => {
                window.phase='request';
                let stream;
                try {
                    stream = await navigator.mediaDevices.getDisplayMedia({video:true,audio:false});
                    window.phase="stream";
                    const track = stream.getVideoTracks()[0];
                    if (track.getSettings().displaySurface !== 'window' || !(track.label==='PaneSet 演示输出' || track.label.split(':')[1]===String(panel))) throw Error('wrong target '+track.label+' expected '+panel);
                    const video=document.createElement('video');
                    video.muted=true;
                    window.phase="loopback";
                    const {a,b,remote}=await window.loopback(stream);
                    video.srcObject=remote;
                    window.phase="play";
                    await video.play();
                    window.phase="sample";
                    const canvas=document.createElement('canvas');
                    canvas.width=161;
                    canvas.height=91;
                    const ctx=canvas.getContext('2d',{willReadFrequently:true});
                    const colors=[],trace=[];
                    for (let i=0;i<36;i++) {
                        await new Promise(r=>setTimeout(r,80));
                        ctx.drawImage(video,0,0,canvas.width,canvas.height);
                        const sample=ctx.getImageData(40,23,81,45).data;
                        for (let offset=0;offset<sample.length;offset+=4) {
                            if (sample[offset]>170 && sample[offset+1]<90 && sample[offset+2]<90)
                                throw Error('red popup in sample '+i);
                        }
                        const middle=4*(22*81+40);
                        const [r,g,b]=sample.subarray(middle,middle+3);
                        trace.push([performance.now()|0,document.title,document.visibilityState,r,g,b,video.videoWidth,video.videoHeight]);
                        colors.push(g>150 && r<100 && b<100?'green':b>150 && r<100 && g<100?'blue':'other');
                    }
                    const stats=await b.getStats();
                    const inbound=[...stats.values()].find(s=>s.type==='inbound-rtp' && s.kind==='video');
                    window.shareResult={colors,trace,decoded:inbound.framesDecoded,freezes:inbound.freezeCount};
                    a.close();
                    b.close();
                } catch(e) {
                    window.shareResult=String(e);
                } finally {
                    stream?.getTracks().forEach(t=>t.stop());
                }
            };
        }""",
            panel,
        )
        tab.mouse.click(200, 200)
        try:
            tab.wait_for_function(
                "window.shareResult !== null", polling=100, timeout=14000
            )
        finally:
            print(app, "capture phase", tab.evaluate("window.phase"), flush=True)
        result = tab.evaluate("window.shareResult")
        assert isinstance(result, dict), result
        print(
            app,
            "WebRTC 127.0.0.1",
            result["decoded"],
            "decoded",
            result["freezes"],
            "freezes",
            flush=True,
        )
        assert result["decoded"] >= 6
        assert result.get("freezes", 0) == 0, result["freezes"]
        colors = result["colors"]
        if "other" in colors or sum(a != b for a, b in zip(colors, colors[1:])) < 5:
            print(
                "trace",
                [
                    v
                    for i, v in enumerate(result["trace"])
                    if i % 4 == 0 or colors[i] == "other"
                ],
                flush=True,
            )
        assert isinstance(colors, list) and set(colors) == {"green", "blue"}, colors
        changes = sum(a != b for a, b in zip(colors, colors[1:]))
        assert changes >= 5, changes
        print(
            app,
            "getDisplayMedia window",
            len(colors),
            "samples",
            changes,
            "changes",
            flush=True,
        )
