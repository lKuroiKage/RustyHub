//! Cielo in movimento dietro le creste dello sfondo. È Design/cielo.js, disegnato dalla scheda video.
use eframe::{egui::*, egui_glow, glow::{self, HasContext}};
use crate::retino::{Calma, RESTA, SOGLIA, Tinte, ZONE};
use std::sync::{Arc, Mutex};

// Scelti dall'utente in Design/Sfondo.html
const LUCE: f32 = 1.25;
pub const VELOCITA: f32 = 0.8;

const VS: &str = "#version 330
void main(){vec2 p=vec2(gl_VertexID==1?3.:-1.,gl_VertexID==2?3.:-1.);gl_Position=vec4(p,0,1);}";
const FS: &str = "#version 330
out vec4 o;uniform vec4 V;uniform float t,luce,lato;uniform vec3 scuro,principale,chiaro,fondo,grigio,tinte[11];uniform vec4 zona[4];uniform int zone;uniform float sfuma,resta,soglia;
float hs(ivec2 p){uint n=uint(p.x)*374761393u+uint(p.y)*668265263u;n=(n^(n>>13u))*1274126177u;return float((n^(n>>16u))&0xffffffu)/16777215.;}
float ru(vec2 p){ivec2 i=ivec2(floor(p));vec2 f=fract(p);f=f*f*f*(f*(f*6.-15.)+10.);return mix(mix(hs(i),hs(i+ivec2(1,0)),f.x),mix(hs(i+ivec2(0,1)),hs(i+ivec2(1,1)),f.x),f.y);}
float fb(vec2 p){return .55*ru(p)+.28*ru(p*2.1+7.)+.17*ru(p*4.3+19.);}
float campo(vec2 u){float a=V.z/V.w;vec2 p=vec2(u.x*a*1.1,u.y*2.6);
 vec2 g=vec2(fb(p*.9+vec2(t*.05,t*.02)),fb(p*.9+vec2(5.-t*.04,t*.03)));return fb(p*vec2(.8,1.1)+2.2*g+vec2(t*.07,-t*.025));}
// con lato > 0 è a quadretti, contati dall'alto a sinistra come in retino.rs
void main(){vec2 q=gl_FragCoord.xy-V.xy;ivec2 k=ivec2(0);if(lato>0.){k=ivec2(q.x/lato,(V.w-q.y)/lato);q=vec2(float(k.x)+.5,V.w/lato-float(k.y)-.5)*lato;}
 vec2 u=q/V.zw;float n=campo(u),L=n*13.,sfuma=fwidth(L)*.5;
 if(lato>0.)sfuma=13.*(abs(campo(u+vec2(lato/V.z,0))-n)+abs(campo(u+vec2(0,lato/V.w))-n));
 float nube=smoothstep(.42,.78,n),d=abs(fract(L-.5)-.5),w=max(sfuma,1e-4),linea=exp(-d*d/(w*w*3.)),alone=exp(-d*d*26.);
 float basso=mix(.45,1.,smoothstep(1.,.25,u.y));
 vec3 c=scuro*scuro*nube*.9+principale*principale*(nube*nube*.35+alone*.16*nube+linea*.30*nube)+chiaro*chiaro*linea*.35*nube*nube;
 c=sqrt(max(fondo*fondo+c*luce*basso,0.));
 if(lato<=0.){o=vec4(c+(hs(ivec2(gl_FragCoord.xy))-.5)/255.,1);return;}
 vec3 pesi=vec3(.35,.5,.15);c*=255.;float l=dot(c,pesi),m=1e9;
 // vicino ai riquadri si abbassa, come in retino.rs
 if(l>soglia&&zone>0){vec2 a=vec2(q.x,V.w-q.y);float f=1.;for(int i=0;i<zone;i++){vec2 d=max(max(zona[i].xy-a,a-zona[i].zw),0.);f=min(f,mix(resta,1.,smoothstep(0.,1.,length(d)/sfuma)));}
  f=(soglia+(l-soglia)*f)/l;c*=f;l*=f;}
 if(l>38.)c+=(float((k.x+k.y)&1)-.5)*min(34.,8.+l*.3)*vec3(1.,.8,.6);
 vec3 x=c;for(int i=0;i<11;i++){vec3 e=tinte[i]-c;float z=dot(e*e,pesi);if(z<m){m=z;x=tinte[i];}}x/=255.;
 float v=hs(k);if(l<46.&&v>.988)x=mix(x,v>.995?mix(chiaro,vec3(1),.6):mix(grigio,chiaro,.3),.55+.45*sin(t*(1.+hs(k.yx)*2.)+v*9e4));
 o=vec4(x,1);}";

/// Un istante dello stesso cielo, senza scheda video: serve all'anteprima dei temi. Segue FS riga per riga.
pub fn quadro(l: u32, a: u32, colori: [Color32; 4]) -> image::RgbaImage {
    const T: f32 = 40.;
    let hs = |x: i32, y: i32| { let mut n = (x as u32).wrapping_mul(374761393).wrapping_add((y as u32).wrapping_mul(668265263)); n = (n ^ (n >> 13)).wrapping_mul(1274126177); ((n ^ (n >> 16)) & 0xffffff) as f32 / 16777215. };
    let mix = |a: f32, b: f32, k: f32| a + (b - a) * k;
    let ru = |x: f32, y: f32| {
        let (i, j) = (x.floor() as i32, y.floor() as i32);
        let s = |f: f32| f * f * f * (f * (f * 6. - 15.) + 10.);
        let (u, v) = (s(x - x.floor()), s(y - y.floor()));
        mix(mix(hs(i, j), hs(i + 1, j), u), mix(hs(i, j + 1), hs(i + 1, j + 1), u), v)
    };
    let fb = |x: f32, y: f32| 0.55 * ru(x, y) + 0.28 * ru(x * 2.1 + 7., y * 2.1 + 7.) + 0.17 * ru(x * 4.3 + 19., y * 4.3 + 19.);
    let liscio = |a: f32, b: f32, x: f32| { let t = ((x - a) / (b - a)).clamp(0., 1.); t * t * (3. - 2. * t) };
    let campo: Vec<f32> = (0..l * a).map(|i| {
        let (px, py) = ((i % l) as f32 / l as f32 * (l as f32 / a as f32) * 1.1, (1. - (i / l) as f32 / a as f32) * 2.6);
        let (gx, gy) = (fb(px * 0.9 + T * 0.05, py * 0.9 + T * 0.02), fb(px * 0.9 + 5. - T * 0.04, py * 0.9 + T * 0.03));
        fb(px * 0.8 + 2.2 * gx + T * 0.07, py * 1.1 + 2.2 * gy - T * 0.025)
    }).collect();
    let q = colori.map(|c| [c.r(), c.g(), c.b()].map(|x| (x as f32 / 255.).powi(2)));
    image::RgbaImage::from_fn(l, a, |x, y| {
        let n = campo[(y * l + x) as usize];
        let vicino = |x: u32, y: u32| (campo[(y * l + x) as usize] - n).abs() * 13.;
        let w = ((vicino((x + 1).min(l - 1), y) + vicino(x, (y + 1).min(a - 1))) * 0.5).max(1e-4);
        let (nube, d) = (liscio(0.42, 0.78, n), ((n * 13. - 0.5).rem_euclid(1.) - 0.5).abs());
        let (linea, alone) = ((-d * d / (w * w * 3.)).exp(), (-d * d * 26.).exp());
        let basso = mix(0.45, 1., liscio(1., 0.25, 1. - y as f32 / a as f32));
        let [scuro, principale, chiaro, fondo] = q;
        let c = [0, 1, 2].map(|k| {
            let c = scuro[k] * nube * 0.9 + principale[k] * (nube * nube * 0.35 + alone * 0.16 * nube + linea * 0.30 * nube) + chiaro[k] * linea * 0.35 * nube * nube;
            ((fondo[k] + c * LUCE * basso).max(0.).sqrt() * 255.).round() as u8
        });
        image::Rgba([c[0], c[1], c[2], 255])
    })
}

type Pezzi = Option<(glow::Program, glow::VertexArray)>;
#[derive(Clone)]
pub struct Cielo(Arc<Mutex<Pezzi>>);

impl Cielo {
    pub fn nuovo(gl: Option<&Arc<glow::Context>>) -> Cielo { Cielo(Arc::new(Mutex::new(gl.and_then(|gl| unsafe { prepara(gl) })))) }
    pub fn disegna(&self, p: &Painter, z: Rect, tempo: f32, [scuro, principale, chiaro, grigio, fondo]: [Color32; 5], pixel: Option<(f32, Tinte)>, calma: Calma) {
        let pezzi = self.0.clone();
        p.add(PaintCallback { rect: z, callback: Arc::new(egui_glow::CallbackFn::new(move |i, pittore| unsafe {
            let Some((prog, vao)) = *pezzi.lock().unwrap() else { return };
            let (gl, v) = (pittore.gl(), i.viewport_in_pixels());
            let u = |n| gl.get_uniform_location(prog, n);
            gl.disable(glow::BLEND);
            gl.use_program(Some(prog));
            gl.bind_vertex_array(Some(vao));
            gl.uniform_4_f32(u("V").as_ref(), v.left_px as f32, v.from_bottom_px as f32, v.width_px as f32, v.height_px as f32);
            gl.uniform_1_f32(u("t").as_ref(), tempo);
            gl.uniform_1_f32(u("luce").as_ref(), LUCE);
            gl.uniform_1_f32(u("lato").as_ref(), pixel.map_or(0., |p| p.0));
            if let Some((_, t)) = &pixel { gl.uniform_3_f32_slice(u("tinte").as_ref(), t.as_flattened()) }
            gl.uniform_1_i32(u("zone").as_ref(), calma.zone.len().min(ZONE) as i32);
            if !calma.zone.is_empty() { gl.uniform_4_f32_slice(u("zona").as_ref(), calma.zone[..calma.zone.len().min(ZONE)].as_flattened()) }
            for (n, v) in [("sfuma", calma.sfuma), ("resta", RESTA), ("soglia", SOGLIA)] { gl.uniform_1_f32(u(n).as_ref(), v) }
            for (n, c) in [("scuro", scuro), ("principale", principale), ("chiaro", chiaro), ("grigio", grigio), ("fondo", fondo)] { gl.uniform_3_f32(u(n).as_ref(), c.r() as f32 / 255., c.g() as f32 / 255., c.b() as f32 / 255.); }
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.enable(glow::BLEND);
        })) });
    }
}
unsafe fn prepara(gl: &glow::Context) -> Pezzi { unsafe {
    let p = gl.create_program().ok()?;
    for (t, s) in [(glow::VERTEX_SHADER, VS), (glow::FRAGMENT_SHADER, FS)] {
        let x = gl.create_shader(t).ok()?;
        gl.shader_source(x, s); gl.compile_shader(x);
        if !gl.get_shader_compile_status(x) { return None }
        gl.attach_shader(p, x);
    }
    gl.link_program(p);
    gl.get_program_link_status(p).then_some((p, gl.create_vertex_array().ok()?))
} }
