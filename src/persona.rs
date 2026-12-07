use std::collections::hash_map::RandomState;
use std::hash::BuildHasher as _;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy)]
pub struct Persona {
    pub user_agent: &'static str,
    pub platform: &'static str,
    pub vendor: &'static str,
    pub cores: u8,
    pub webgl_vendor: &'static str,
    pub webgl_renderer: &'static str,
    pub canvas_seed: u32,
}

const PERSONAS: &[Persona] = &[
    Persona {
        user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:147.0) Gecko/20100101 Firefox/147.0",
        platform: "Win32",
        vendor: "",
        cores: 8,
        webgl_vendor: "Google Inc. (Intel)",
        webgl_renderer: "ANGLE (Intel, Intel(R) UHD Graphics 620 Direct3D11 vs_5_0 ps_5_0, D3D11)",
        canvas_seed: 1,
    },
    Persona {
        user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:147.0) Gecko/20100101 Firefox/147.0",
        platform: "Win32",
        vendor: "",
        cores: 8,
        webgl_vendor: "Google Inc. (NVIDIA)",
        webgl_renderer: "ANGLE (NVIDIA, NVIDIA GeForce GTX 1660 Direct3D11 vs_5_0 ps_5_0, D3D11)",
        canvas_seed: 1,
    },
    Persona {
        user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:147.0) Gecko/20100101 Firefox/147.0",
        platform: "Win32",
        vendor: "",
        cores: 8,
        webgl_vendor: "Google Inc. (AMD)",
        webgl_renderer: "ANGLE (AMD, AMD Radeon(TM) Graphics Direct3D11 vs_5_0 ps_5_0, D3D11)",
        canvas_seed: 1,
    },
    Persona {
        user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:147.0) Gecko/20100101 Firefox/147.0",
        platform: "MacIntel",
        vendor: "",
        cores: 8,
        webgl_vendor: "Apple",
        webgl_renderer: "Apple M2",
        canvas_seed: 1,
    },
    Persona {
        user_agent: "Mozilla/5.0 (X11; Linux x86_64; rv:147.0) Gecko/20100101 Firefox/147.0",
        platform: "Linux x86_64",
        vendor: "",
        cores: 8,
        webgl_vendor: "Mesa",
        webgl_renderer: "Mesa Intel(R) Xe Graphics (TGL GT2)",
        canvas_seed: 1,
    },
    Persona {
        user_agent: "Mozilla/5.0 (X11; Ubuntu; Linux x86_64; rv:147.0) Gecko/20100101 Firefox/147.0",
        platform: "Linux x86_64",
        vendor: "",
        cores: 8,
        webgl_vendor: "Mesa",
        webgl_renderer: "AMD Radeon Graphics (radeonsi, renoir, LLVM 18.1.3, DRM 3.57)",
        canvas_seed: 1,
    },
];

#[expect(clippy::cast_possible_truncation)]
pub fn pick_random() -> Persona {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    let h = RandomState::new().hash_one(nanos);
    let mut p = PERSONAS[(h as usize) % PERSONAS.len()];
    p.canvas_seed = ((h >> 16) as u32) | 1;
    p
}

impl Persona {
    pub fn spoof_script(self) -> String {
        format!(
            r"(function(){{
const def=(o,k,v)=>{{try{{Object.defineProperty(o,k,{{get:()=>v,configurable:true}})}}catch{{}}}};
def(Navigator.prototype,'platform',{plat:?});
def(Navigator.prototype,'vendor',{vend:?});
def(Navigator.prototype,'hardwareConcurrency',{cores});
def(Navigator.prototype,'language','en-US');
def(Navigator.prototype,'languages',Object.freeze(['en-US','en']));
const patchGL=(C)=>{{if(!C||!C.prototype||!C.prototype.getParameter)return;
const orig=C.prototype.getParameter;
C.prototype.getParameter=function(p){{
if(p===0x9245||p===0x1F00)return {gl_v:?};
if(p===0x9246||p===0x1F01)return {gl_r:?};
return orig.call(this,p);}};}};
patchGL(globalThis.WebGLRenderingContext);
patchGL(globalThis.WebGL2RenderingContext);
const seed={seed}>>>0;
const nudge=(d)=>{{let x=(seed^d.length)>>>0,hits=0;
for(let i=0;i+3<d.length&&hits<16;i+=4){{
if(d[i+3]===0)continue;
x^=x<<13;x^=x>>>17;x^=x<<5;
if((x&7)!==0)continue;
const ch=(x>>>3)%3;d[i+ch]^=1;hits++;}}}};
const C2=globalThis.CanvasRenderingContext2D;
const origGet=C2&&C2.prototype&&C2.prototype.getImageData;
if(origGet){{
C2.prototype.getImageData=function(x,y,w,h){{
const img=origGet.call(this,x,y,w,h);
if(img&&img.data)nudge(img.data);
return img;}};}}
const HC=globalThis.HTMLCanvasElement;
if(HC&&HC.prototype&&origGet){{
const cloneNoisy=(src)=>{{
if(!src.width||!src.height)return src;
const tmp=document.createElement('canvas');
tmp.width=src.width;tmp.height=src.height;
const tc=tmp.getContext('2d');
if(!tc)return src;
tc.drawImage(src,0,0);
const img=origGet.call(tc,0,0,tmp.width,tmp.height);
if(img&&img.data){{nudge(img.data);tc.putImageData(img,0,0);}}
return tmp;}};
if(HC.prototype.toDataURL){{
const origUrl=HC.prototype.toDataURL;
HC.prototype.toDataURL=function(...a){{
try{{return origUrl.apply(cloneNoisy(this),a);}}catch{{return origUrl.apply(this,a);}}}};}}
if(HC.prototype.toBlob){{
const origBlob=HC.prototype.toBlob;
HC.prototype.toBlob=function(...a){{
try{{return origBlob.apply(cloneNoisy(this),a);}}catch{{return origBlob.apply(this,a);}}}};}}}}
const AP=globalThis.Animation&&Animation.prototype;
if(AP){{
for(const m of ['play','pause','cancel','finish','reverse','commitStyles','updatePlaybackRate']){{
if(typeof AP[m]!=='function')AP[m]=function(){{}};}}
for(const p of ['ready','finished']){{
if(!(p in AP))def(AP,p,Promise.resolve());}}}}
}})();",
            plat = self.platform,
            vend = self.vendor,
            cores = self.cores,
            gl_v = self.webgl_vendor,
            gl_r = self.webgl_renderer,
            seed = self.canvas_seed,
        )
    }
}
