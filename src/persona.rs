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
    pub canvas_seed: u8,
}

const PERSONAS: &[Persona] = &[
    Persona {
        user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        platform: "Win32",
        vendor: "Google Inc.",
        cores: 8,
        webgl_vendor: "Google Inc. (Intel)",
        webgl_renderer: "ANGLE (Intel, Intel(R) UHD Graphics 620 Direct3D11 vs_5_0 ps_5_0, D3D11)",
        canvas_seed: 1,
    },
    Persona {
        user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        platform: "MacIntel",
        vendor: "Google Inc.",
        cores: 8,
        webgl_vendor: "Google Inc. (Apple)",
        webgl_renderer: "ANGLE (Apple, ANGLE Metal Renderer: Apple M2, Unspecified Version)",
        canvas_seed: 1,
    },
    Persona {
        user_agent: "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        platform: "Linux x86_64",
        vendor: "Google Inc.",
        cores: 8,
        webgl_vendor: "Google Inc. (Intel)",
        webgl_renderer: "ANGLE (Intel, Mesa Intel(R) UHD Graphics 620 (KBL GT2), OpenGL 4.6)",
        canvas_seed: 1,
    },
    Persona {
        user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:133.0) Gecko/20100101 Firefox/133.0",
        platform: "Win32",
        vendor: "",
        cores: 8,
        webgl_vendor: "Google Inc. (NVIDIA)",
        webgl_renderer: "ANGLE (NVIDIA, NVIDIA GeForce GTX 1660 Direct3D11 vs_5_0 ps_5_0, D3D11)",
        canvas_seed: 1,
    },
    Persona {
        user_agent: "Mozilla/5.0 (X11; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0",
        platform: "Linux x86_64",
        vendor: "",
        cores: 8,
        webgl_vendor: "Mesa",
        webgl_renderer: "Mesa Intel(R) Xe Graphics (TGL GT2)",
        canvas_seed: 1,
    },
    Persona {
        user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0",
        platform: "Win32",
        vendor: "Google Inc.",
        cores: 8,
        webgl_vendor: "Google Inc. (AMD)",
        webgl_renderer: "ANGLE (AMD, AMD Radeon(TM) Graphics Direct3D11 vs_5_0 ps_5_0, D3D11)",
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
    p.canvas_seed = ((h >> 8) % 251) as u8 + 1;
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
const patchGL=(C)=>{{if(!C||!C.prototype||!C.prototype.getParameter)return;
const orig=C.prototype.getParameter;
C.prototype.getParameter=function(p){{
if(p===0x9245||p===0x1F00)return {gl_v:?};
if(p===0x9246||p===0x1F01)return {gl_r:?};
return orig.call(this,p);}};}};
patchGL(globalThis.WebGLRenderingContext);
patchGL(globalThis.WebGL2RenderingContext);
const seed={seed};
const C2=globalThis.CanvasRenderingContext2D;
if(C2&&C2.prototype&&C2.prototype.getImageData){{
const origGet=C2.prototype.getImageData;
C2.prototype.getImageData=function(x,y,w,h){{
const img=origGet.call(this,x,y,w,h);
if(img&&img.data&&img.data.length>3){{const i=((seed*4)%img.data.length)&~3;img.data[i]^=1;}}
return img;}};}}
const HC=globalThis.HTMLCanvasElement;
if(HC&&HC.prototype&&HC.prototype.toDataURL){{
const origUrl=HC.prototype.toDataURL;
HC.prototype.toDataURL=function(...a){{
try{{const c=this.getContext&&this.getContext('2d');
if(c&&this.width>0&&this.height>0){{const d=c.getImageData(0,0,1,1);c.putImageData(d,0,0);}}}}catch{{}}
return origUrl.apply(this,a);}};}}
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
