from pathlib import Path
import sys
import re
import base64
import argparse
import subprocess
import tempfile
from playwright.sync_api import sync_playwright

home = Path(__file__).resolve().parent
root = home.parent


def run(cmd, **kw):
    return subprocess.run(cmd, check=True, encoding="utf8", **kw)


def readback(script, wasm):
    with sync_playwright() as pl:
        b = pl.chromium.launch(
            headless=True,
            channel="msedge" if sys.platform == "win32" else None,
            args=["--disable-background-networking", "--disable-extensions"],
        )
        page = b.new_page(offline=True)
        page.goto((root / "Workbench.html").as_uri())
        samples = page.evaluate(script)
        values = page.evaluate(
            """async({bytes,samples})=>{
    const raw=Uint8Array.from(atob(bytes),ch=>ch.charCodeAt(0));
    const {instance}=await WebAssembly.instantiate(raw,{});
    return samples.map(([axis,kind,width,corner,progress])=>{
      const values=[];
      for(let i=0;i<48;i++){
       const n=instance.exports.coordinate(axis==='x'?1:0,['pair','child','tight'].indexOf(kind),width,corner,progress,i);
       if(Number.isNaN(n))break;
       values.push(n)
      }
      return values
    })
  }""",
            dict(bytes=base64.b64encode(wasm).decode(), samples=samples),
        )
        b.close()
        return samples, values


def points(axis, path):
    if not path:
        return []
    numbers = [float(n) for n in re.findall(r"-?\d+(?:\.\d+)?(?:e-?\d+)?", path)]
    (
        left,
        y,
        r,
        z,
        rx,
        y1,
        tx,
        ry,
        tr,
        h,
        rx1,
        yy,
        wr,
        gap,
        bleed,
        xl,
        y2,
        lx,
        yy2,
        tl,
        ly,
        tl2,
        h2,
        lx1,
        y3,
        xl1,
        y4,
    ) = numbers
    vertices = [
        (left, y),
        (r, y),
        (r, z),
        (rx, y1),
        (tx, ry),
        (tr, h),
        (2 * tr - tx, 2 * h - ry),
        (rx1, yy),
        (wr, gap),
        (r, gap + bleed),
        (xl, gap + bleed),
        (xl, y2),
        (lx, yy2),
        (tl, ly),
        (tl2, h2),
        (2 * tl2 - tl, 2 * h2 - ly),
        (lx1, y3),
        (xl1, y4),
    ]
    return [c for a, b in vertices for c in ((b, a) if axis == "x" else (a, b))]


script = """()=>{
 const root=document.createElement('div');
 document.body.replaceChildren(root);
 const results=[];
 for(const axis of ['x','y'])for(const kind of ['pair','child','tight']){
  const c=PaneSet.JoinedSurface({axis,parts:['',''],joins:[kind]});
  root.replaceChildren(c);
  const j=c.joints[0],path=j.querySelector('path');
  for(const w of [48,64,65,96,144,236.5,240,288,360,720]){
   c.style.width=(axis==='x'?260:w)+'px';c.style.height=(axis==='x'?w:260)+'px';
   c.firstElementChild.style.borderRadius=(w<65?8:16)+'px';
   for(const p of [0,.37,.7,.779,.78,1]){
    j.setProgress(p);
    const r=j.getBoundingClientRect();
    const offset=parseFloat(c.style.getPropertyValue('--rest-offset'));
    const gap=parseFloat(j.style.getPropertyValue('--joint-space'));
    const radius=parseFloat(c.firstElementChild.style.borderRadius);
    const contour=path.getAttribute('d');
    results.push([axis,kind,axis==='x'?r.height:r.width,radius,p,gap,offset,contour]);
    for(const factor of [.365,.7,1.25,2]){
     c.style.transform='scale('+factor+')';
     j.setProgress(p);
     if(path.getAttribute('d')!==contour || parseFloat(j.style.getPropertyValue('--joint-space'))!==gap)
      throw Error('scaled path: '+[axis,kind,w,p,factor])
    }
    c.style.removeProperty('transform')
   }
  }
 }
 return results
}"""


def verify():
    parser = argparse.ArgumentParser()
    parser.add_argument("--sysroot", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        wasm = Path(tmp) / "joint.wasm"
        compiler = [
            "rustc",
            "--edition=2024",
            "-D",
            "warnings",
            "--target",
            "wasm32-unknown-unknown",
            "--crate-type",
            "cdylib",
            "-O",
        ]
        if args.sysroot:
            compiler += ["--sysroot", args.sysroot]
        run(compiler + [home / "verify.rs", "-o", wasm])
        samples, values = readback(script, wasm.read_bytes())
    errors = []
    for pos, (sample, actual) in enumerate(zip(samples, values, strict=True)):
        axis, kind, span, radius, progress, gap, offset, path = sample
        expected = [gap, offset] + points(axis, path)
        if len(expected) != len(actual):
            raise ValueError((pos, sample, actual))
        errors.append(max(abs(a - b) for a, b in zip(expected, actual)))
    if max(errors) > 0.00001:
        raise ValueError((max(errors), samples[errors.index(max(errors))]))
    print("路径比较", len(errors), "最大坐标差", max(errors))


if __name__ == "__main__":
    verify()
