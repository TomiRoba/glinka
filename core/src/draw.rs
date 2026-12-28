//! Thin helpers over OpenGL ES 2.0.

use glow::HasContext;

pub type Gl = glow::Context;

pub struct Program {
    pub id: glow::Program,
    names: std::cell::RefCell<std::collections::HashMap<&'static str, Option<glow::UniformLocation>>>,
}

const HEAD_V: &str = "#version 100\nprecision highp float;\n";
const HEAD_F: &str = "#version 100\n#ifdef GL_FRAGMENT_PRECISION_HIGH\nprecision highp float;\n#else\nprecision mediump float;\n#endif\n";

impl Program {
    /// Attributes get their numbers in the order given.
    pub fn new(gl: &Gl, defines: &str, vs: &str, fs: &str, attributes: &[&str]) -> Result<Program, String> {
        unsafe {
            let id = gl.create_program()?;
            for (kind, head, text) in [(glow::VERTEX_SHADER, HEAD_V, vs), (glow::FRAGMENT_SHADER, HEAD_F, fs)] {
                let s = gl.create_shader(kind)?;
                gl.shader_source(s, &format!("{head}{defines}\n{text}"));
                gl.compile_shader(s);
                if !gl.get_shader_compile_status(s) {
                    return Err(format!("{defines}: {}", gl.get_shader_info_log(s)));
                }
                gl.attach_shader(id, s);
                gl.delete_shader(s);
            }
            for (i, a) in attributes.iter().enumerate() {
                gl.bind_attrib_location(id, i as u32, a);
            }
            gl.link_program(id);
            if !gl.get_program_link_status(id) {
                return Err(format!("{defines}: {}", gl.get_program_info_log(id)));
            }
            Ok(Program { id, names: Default::default() })
        }
    }

    pub fn at(&self, gl: &Gl, name: &'static str) -> Option<glow::UniformLocation> {
        *self.names.borrow_mut().entry(name).or_insert_with(|| unsafe { gl.get_uniform_location(self.id, name) })
    }
    pub fn bind(&self, gl: &Gl) {
        unsafe { gl.use_program(Some(self.id)) }
    }
    pub fn f(&self, gl: &Gl, name: &'static str, v: f32) {
        unsafe { gl.uniform_1_f32(self.at(gl, name).as_ref(), v) }
    }
    pub fn i(&self, gl: &Gl, name: &'static str, v: i32) {
        unsafe { gl.uniform_1_i32(self.at(gl, name).as_ref(), v) }
    }
    pub fn v2(&self, gl: &Gl, name: &'static str, v: [f32; 2]) {
        unsafe { gl.uniform_2_f32(self.at(gl, name).as_ref(), v[0], v[1]) }
    }
    pub fn v3(&self, gl: &Gl, name: &'static str, v: impl Into<[f32; 3]>) {
        let v = v.into();
        unsafe { gl.uniform_3_f32(self.at(gl, name).as_ref(), v[0], v[1], v[2]) }
    }
    pub fn v4(&self, gl: &Gl, name: &'static str, v: [f32; 4]) {
        unsafe { gl.uniform_4_f32(self.at(gl, name).as_ref(), v[0], v[1], v[2], v[3]) }
    }
    pub fn m(&self, gl: &Gl, name: &'static str, v: &glam::Mat4) {
        unsafe { gl.uniform_matrix_4_f32_slice(self.at(gl, name).as_ref(), false, &v.to_cols_array()) }
    }
}

pub fn bytes<T: Copy>(v: &[T]) -> &[u8] {
    // Only used with plain numbers without gaps.
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), std::mem::size_of_val(v)) }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Wrap { Repeat, Clamp }

/// Uploads a picture with 1, 3 or 4 bytes per pixel.
pub fn texture(gl: &Gl, w: usize, h: usize, channels: usize, data: Option<&[u8]>, wrap: Wrap, mips: bool) -> glow::Texture {
    let format = match channels { 1 => glow::LUMINANCE, 3 => glow::RGB, _ => glow::RGBA };
    unsafe {
        let t = gl.create_texture().expect("texture");
        gl.bind_texture(glow::TEXTURE_2D, Some(t));
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
        gl.tex_image_2d(glow::TEXTURE_2D, 0, format as i32, w as i32, h as i32, 0, format, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(data));
        let wrap = if wrap == Wrap::Repeat { glow::REPEAT } else { glow::CLAMP_TO_EDGE } as i32;
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, wrap);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, wrap);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, if mips { glow::LINEAR_MIPMAP_LINEAR } else { glow::LINEAR } as i32);
        if mips && data.is_some() { gl.generate_mipmap(glow::TEXTURE_2D); }
        t
    }
}

/// Six faces below each other.
pub fn cube(gl: &Gl, n: usize, data: &[u8], mips: bool) -> glow::Texture {
    unsafe {
        let t = gl.create_texture().expect("texture");
        gl.bind_texture(glow::TEXTURE_CUBE_MAP, Some(t));
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
        for f in 0..6 {
            let s = &data[f * n * n * 3..(f + 1) * n * n * 3];
            gl.tex_image_2d(glow::TEXTURE_CUBE_MAP_POSITIVE_X + f as u32, 0, glow::RGB as i32, n as i32, n as i32, 0, glow::RGB, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(Some(s)));
        }
        for (k, v) in [(glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_MIN_FILTER, if mips { glow::LINEAR_MIPMAP_LINEAR } else { glow::LINEAR })] {
            gl.tex_parameter_i32(glow::TEXTURE_CUBE_MAP, k, v as i32);
        }
        if mips { gl.generate_mipmap(glow::TEXTURE_CUBE_MAP); }
        t
    }
}

pub fn decode(webp: &[u8]) -> (usize, usize, Vec<u8>) {
    let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(webp)).expect("picture");
    let (w, h) = d.dimensions();
    let mut out = vec![0; d.output_buffer_size().expect("size")];
    d.read_image(&mut out).expect("picture");
    if d.has_alpha() {
        out = out.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    }
    (w as usize, h as usize, out)
}

/// Picture with a cover, as it is stored.
pub fn decode_rgba(webp: &[u8]) -> (usize, usize, Vec<u8>) {
    let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(webp)).expect("picture");
    let (w, h) = d.dimensions();
    let mut out = vec![0; d.output_buffer_size().expect("size")];
    d.read_image(&mut out).expect("picture");
    (w as usize, h as usize, out)
}

/// The same, its colours already multiplied by the cover.
pub fn decode_clear(webp: &[u8]) -> (usize, usize, Vec<u8>) {
    let (w, h, mut out) = decode_rgba(webp);
    for p in out.chunks_exact_mut(4) { for i in 0..3 { p[i] = (p[i] as u16 * p[3] as u16 / 255) as u8; } }
    (w, h, out)
}

pub fn bind(gl: &Gl, unit: u32, t: Option<glow::Texture>) {
    unsafe {
        gl.active_texture(glow::TEXTURE0 + unit);
        gl.bind_texture(glow::TEXTURE_2D, t);
    }
}
pub fn bind_cube(gl: &Gl, unit: u32, t: Option<glow::Texture>) {
    unsafe {
        gl.active_texture(glow::TEXTURE0 + unit);
        gl.bind_texture(glow::TEXTURE_CUBE_MAP, t);
    }
}

pub struct Buffer {
    pub v: glow::Buffer,
    pub i: glow::Buffer,
    pub count: i32,
}

impl Buffer {
    pub fn new(gl: &Gl) -> Buffer {
        unsafe { Buffer { v: gl.create_buffer().expect("buffer"), i: gl.create_buffer().expect("buffer"), count: 0 } }
    }
    pub fn fill<T: Copy>(&mut self, gl: &Gl, v: &[T], i: &[u16], usage: u32) {
        unsafe {
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.v));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes(v), usage);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(self.i));
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, bytes(i), usage);
        }
        self.count = i.len() as i32;
    }
    /// Size, type, normalised for each attribute, tightly packed.
    pub fn bind(&self, gl: &Gl, layout: &[(i32, u32, bool)]) {
        let size = |t: u32| match t { glow::FLOAT => 4, glow::UNSIGNED_SHORT | glow::SHORT => 2, _ => 1 };
        let stride: i32 = layout.iter().map(|l| l.0 * size(l.1)).sum();
        unsafe {
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.v));
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(self.i));
            let mut at = 0;
            for (k, l) in layout.iter().enumerate() {
                gl.enable_vertex_attrib_array(k as u32);
                gl.vertex_attrib_pointer_f32(k as u32, l.0, l.1, l.2, stride, at);
                at += l.0 * size(l.1);
            }
            for k in layout.len() as u32..8 { gl.disable_vertex_attrib_array(k); }
        }
    }
    pub fn draw(&self, gl: &Gl, from: i32, count: i32) {
        if count > 0 { unsafe { gl.draw_elements(glow::TRIANGLES, count, glow::UNSIGNED_SHORT, from * 2) } }
    }
}

/// A picture that can be drawn into.
pub struct Target { pub fbo: glow::Framebuffer, pub depth: glow::Renderbuffer, pub t: glow::Texture, pub w: i32, pub h: i32 }

impl Target {
    /// Makes small copies of the picture, so that it can be shown small. Sides must be powers of two.
    pub fn smooth(&self, gl: &Gl) {
        unsafe {
            bind(gl, 0, Some(self.t));
            gl.generate_mipmap(glow::TEXTURE_2D);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR_MIPMAP_LINEAR as i32);
        }
    }

    pub fn new(gl: &Gl, w: i32, h: i32) -> Option<Target> {
        let t = texture(gl, w as usize, h as usize, 4, None, Wrap::Clamp, false);
        unsafe {
            let fbo = gl.create_framebuffer().ok()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(t), 0);
            let depth = gl.create_renderbuffer().ok()?;
            gl.bind_renderbuffer(glow::RENDERBUFFER, Some(depth));
            gl.renderbuffer_storage(glow::RENDERBUFFER, glow::DEPTH_COMPONENT16, w, h);
            gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::RENDERBUFFER, Some(depth));
            let ok = gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE;
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            let r = Target { fbo, depth, t, w, h };
            if ok { Some(r) } else { r.free(gl); None }
        }
    }
    pub fn free(&self, gl: &Gl) {
        unsafe {
            gl.delete_framebuffer(self.fbo);
            gl.delete_renderbuffer(self.depth);
            gl.delete_texture(self.t);
        }
    }
}
