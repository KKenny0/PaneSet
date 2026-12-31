import base64
import time
from playwright.sync_api import sync_playwright


def setup_loopback(page):
    page.evaluate("""() => {
        window.loopback = async (stream) => {
            const track=stream.getVideoTracks()[0];
            track.enabled=false;
            const a=new RTCPeerConnection({iceServers:[]});
            const b=new RTCPeerConnection({iceServers:[]});
            const pending=[];
            for(const [x,y] of [[a,b],[b,a]]) {
                x.onicecandidate=({candidate:c})=>{
                    if(!c || c.protocol!=='udp' || c.type!=='host') return;
                    const obj=c.toJSON();
                    const fields=obj.candidate.split(' ');
                    fields[4]='127.0.0.1';
                    obj.candidate=fields.join(' ');
                    if(y.remoteDescription) y.addIceCandidate(obj);
                    else pending.push([y,obj]);
                };
            }
            let remote;
            b.ontrack=e=>{remote=e.streams[0]};
            a.addTrack(track,stream);
            const offer=await a.createOffer();
            await a.setLocalDescription(offer);
            await b.setRemoteDescription(offer);
            const answer=await b.createAnswer();
            await b.setLocalDescription(answer);
            await a.setRemoteDescription(answer);
            for (const [peer,ice] of pending) await peer.addIceCandidate(ice);
            for(let i=0;i<80 && b.connectionState!=='connected';i++)
                await new Promise(r=>setTimeout(r,50));
            for(const peer of [a,b]){
                const stats=await peer.getStats();
                const transport=[...stats.values()].find(v=>v.type==='transport');
                const pair=stats.get(transport?.selectedCandidatePairId);
                if(!pair || stats.get(pair.remoteCandidateId)?.address!=='127.0.0.1')
                    throw Error('loopback required');
            }
            track.enabled=true;
            return {a,b,remote};
        };
    }""")


def verify_loopback(image, panel):
    with sync_playwright() as p:
        browser = p.chromium.launch(
            channel="chrome",
            headless=True,
            args=[
                "--allow-loopback-in-peer-connection",
                "--disable-background-networking",
            ],
        )
        try:
            page = browser.new_page()
            setup_loopback(page)
            page.evaluate("""async () => {
                const sender=document.createElement('canvas');
                sender.width=160;
                sender.height=90;
                const output=sender.getContext('2d');
                const stream=sender.captureStream(20);
                const video=document.createElement('video');
                video.muted=true;
                const result=document.createElement('canvas');
                result.width=160;
                result.height=90;
                const ctx=result.getContext('2d',{willReadFrequently:true});
                const samples=[];
                function sample(){
                    ctx.drawImage(video,0,0,160,90);
                    const [r,g,b]=ctx.getImageData(80,45,1,1).data;
                    samples.push(g>150 && b<100?'green':b>150 && g<100?'blue':'other');
                    video.requestVideoFrameCallback(sample);
                }
                const {a,b,remote}=await window.loopback(stream);
                video.srcObject=remote;
                video.play();
                video.requestVideoFrameCallback(sample);
                window.feed=encoded=>{
                    const data=Uint8ClampedArray.from(atob(encoded),x=>x.charCodeAt(0));
                    output.putImageData(new ImageData(data,160,90),0,0);
                };
                window.finish=async()=>{
                    const stats=await b.getStats();
                    const videoStats=[...stats.values()].find(v=>v.type==='inbound-rtp' && v.kind==='video');
                    a.close();b.close();
                    stream.getTracks().forEach(t=>t.stop());
                    return {samples,decoded:videoStats.framesDecoded,freezes:videoStats.freezeCount};
                };
            }""")
            import numpy as np

            rgba = np.full((90, 160, 4), 255, dtype=np.uint8)
            for _ in range(60):
                rgba[:, :, :3] = image(panel)[::6, ::6, ::-1]
                page.evaluate(
                    "data=>window.feed(data)", base64.b64encode(rgba).decode()
                )
                time.sleep(0.05)
            result = page.evaluate("window.finish()")
            samples = result["samples"]
            changes = sum(a != b for a, b in zip(samples, samples[1:]))
            print(
                "WebRTC 127.0.0.1",
                result["decoded"],
                "decoded",
                result["freezes"],
                "freezes",
                changes,
                "changes",
                flush=True,
            )
            assert result["decoded"] >= 25 and result["freezes"] == 0
            assert set(samples) == {"blue", "green"} and changes >= 6, samples
        finally:
            browser.close()
