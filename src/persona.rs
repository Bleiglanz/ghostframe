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
}

const PERSONAS: &[Persona] = &[
    Persona {
        user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        platform: "Win32",
        vendor: "Google Inc.",
        cores: 8,
        webgl_vendor: "Google Inc. (Intel)",
        webgl_renderer: "ANGLE (Intel, Intel(R) UHD Graphics 620 Direct3D11 vs_5_0 ps_5_0, D3D11)",
    },
    Persona {
        user_agent: "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        platform: "MacIntel",
        vendor: "Google Inc.",
        cores: 8,
        webgl_vendor: "Google Inc. (Apple)",
        webgl_renderer: "ANGLE (Apple, ANGLE Metal Renderer: Apple M2, Unspecified Version)",
    },
    Persona {
        user_agent: "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        platform: "Linux x86_64",
        vendor: "Google Inc.",
        cores: 8,
        webgl_vendor: "Google Inc. (Intel)",
        webgl_renderer: "ANGLE (Intel, Mesa Intel(R) UHD Graphics 620 (KBL GT2), OpenGL 4.6)",
    },
    Persona {
        user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:133.0) Gecko/20100101 Firefox/133.0",
        platform: "Win32",
        vendor: "",
        cores: 8,
        webgl_vendor: "Google Inc. (NVIDIA)",
        webgl_renderer: "ANGLE (NVIDIA, NVIDIA GeForce GTX 1660 Direct3D11 vs_5_0 ps_5_0, D3D11)",
    },
    Persona {
        user_agent: "Mozilla/5.0 (X11; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0",
        platform: "Linux x86_64",
        vendor: "",
        cores: 8,
        webgl_vendor: "Mesa",
        webgl_renderer: "Mesa Intel(R) Xe Graphics (TGL GT2)",
    },
    Persona {
        user_agent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36 Edg/131.0.0.0",
        platform: "Win32",
        vendor: "Google Inc.",
        cores: 8,
        webgl_vendor: "Google Inc. (AMD)",
        webgl_renderer: "ANGLE (AMD, AMD Radeon(TM) Graphics Direct3D11 vs_5_0 ps_5_0, D3D11)",
    },
];

#[expect(clippy::cast_possible_truncation)]
pub fn pick_random() -> Persona {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    let idx = (RandomState::new().hash_one(nanos) as usize) % PERSONAS.len();
    PERSONAS[idx]
}

impl Persona {
    pub fn spoof_script(self) -> String {
        format!(
            r"(function(){{
const def=(o,k,v)=>{{try{{Object.defineProperty(o,k,{{get:()=>v,configurable:true}})}}catch{{}}}};
def(Navigator.prototype,'platform',{plat:?});
def(Navigator.prototype,'vendor',{vend:?});
def(Navigator.prototype,'hardwareConcurrency',{cores});
const patch=(C)=>{{if(!C||!C.prototype||!C.prototype.getParameter)return;
const orig=C.prototype.getParameter;
C.prototype.getParameter=function(p){{
if(p===0x9245||p===0x1F00)return {gl_v:?};
if(p===0x9246||p===0x1F01)return {gl_r:?};
return orig.call(this,p);}};}};
patch(globalThis.WebGLRenderingContext);
patch(globalThis.WebGL2RenderingContext);
}})();",
            plat = self.platform,
            vend = self.vendor,
            cores = self.cores,
            gl_v = self.webgl_vendor,
            gl_r = self.webgl_renderer,
        )
    }
}
