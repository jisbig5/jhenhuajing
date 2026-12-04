//! 真·抓屏毛玻璃（glow 0.14，eframe 0.29 同款）。
//!
//! 原理：在 egui 绘制回调里拿当前 framebuffer，把「盒子底下已经画好的像素」抓到纹理，
//! 两遍分离式高斯模糊（水平→竖直），再把模糊结果连同色调／圆角合成回同一 framebuffer。
//! 因为抓的是屏幕实际像素而非静态壁纸，壁纸轮播、翻页特效、悬停变化都会实时跟着糊。
//!
//! 不碰文件、不写盘、不建私有库——纯渲染层，符合兼容性铁律。
//! 不使用 backdrop-blur-glow：那套要 glow 0.17 + egui 0.34，与本项目 eframe 0.29 不兼容。

use glow::HasContext;

/// 把一块真抓屏毛玻璃回调投到 painter。rect 为屏幕点坐标；底下像素须已画好。
/// `glass` 与 `cfg` 值由调用方传入（避免闭包持有 App 借用）。
/// 每幀真毛玻璃的最大塊數。抓屏是同步 GPU 讀回（copy_tex_sub_image_2d），
/// 一塊就足以讓管線停頓；多塊並行等於把主執行緒拖死。其餘退化成呼叫方
/// 原本就畫的普通半透明填充，可讀性不變。
const MAX_GLASS_PER_FRAME: usize = 1;

/// 互動期間暫停抓屏毛玻璃。
///
/// `frost()` 必須從目前 framebuffer 同步讀回像素；按滑鼠／開選單時 egui 每個
/// hover 都重繪，一幀多次讀回會讓介面直接卡死。空閒時才做真毛玻璃，互動時
/// 退化成呼叫方原本就畫的半透明填充——效果還在，手感不卡。
pub fn glass_interaction_pause(ui: &egui::Ui) -> bool {
    ui.ctx().input(|i| {
        i.pointer.primary_down()
            || i.pointer.secondary_down()
            || i.pointer.middle_down()
            || i.pointer.primary_clicked()
            || i.pointer.secondary_clicked()
            || i.smooth_scroll_delta.x.abs() > 0.1 || i.smooth_scroll_delta.y.abs() > 0.1
            || i.raw_scroll_delta.x.abs() > 0.1 || i.raw_scroll_delta.y.abs() > 0.1
    })
}

pub fn paint_glass(
    ui: &mut egui::Ui,
    glass: &std::sync::Arc<std::sync::Mutex<Option<GlassGL>>>,
    rect: egui::Rect,
    radius_pt: f32,
    tint_alpha: f32,
    round_pt: f32,
    tint_rgb: [f32; 3],
) {
    // 互動中（含右鍵選單正在開合）直接跳過抓屏：同步讀回在連續重繪時會卡死主執行緒。
    // 呼叫方在其後無條件畫普通半透明填充，退化不影響可讀性。
    if glass_interaction_pause(ui) { return; }
    // 每幀預算：以 input.time 當幀 key（同一幀內相同），跨頁共用同一 ctx（同一幀只畫一頁）。
    let frame = ui.ctx().input(|i| i.time);
    let key = egui::Id::new("jhhj_glass_frame_budget");
    let (last, used) = ui.ctx().data(|d| d.get_temp::<(f64, usize)>(key).unwrap_or((-1.0, 0)));
    let used = if (last - frame).abs() < 1e-9 { used } else { 0 };
    if used >= MAX_GLASS_PER_FRAME { return; }
    ui.ctx().data_mut(|d| d.insert_temp(key, (frame, used + 1)));

    let g = glass.clone();
    let ppp = ui.ctx().pixels_per_point();
    ui.painter().add(egui::Shape::Callback(egui::PaintCallback {
        rect,
        callback: std::sync::Arc::new(egui_glow::CallbackFn::new(move |info, painter| {
            let Ok(mut guard) = g.lock() else { return; };
            let Some(gg) = guard.as_mut() else { return; };
            // 点 → 物理像素，并翻成 GL 左下原点。
            let x = (info.viewport.min.x * ppp).round() as i32;
            let y_top = (info.viewport.min.y * ppp).round() as i32;
            let w = (info.viewport.width() * ppp).round() as i32;
            let h = (info.viewport.height() * ppp).round() as i32;
            let y = info.screen_size_px[1] as i32 - y_top - h;
            let _ = gg.frost(
                painter.gl(),
                (x, y, w, h),
                info.screen_size_px[0], info.screen_size_px[1],
                radius_pt * ppp,
                [tint_rgb[0], tint_rgb[1], tint_rgb[2], tint_alpha],
                round_pt * ppp,
            );
        })),
    }));
}

/// 一次抓屏模糊要用的 GL 资源。 lifetimes 由 eframe 的 gl context 持有，这里只存句柄。
pub struct GlassGL {
    program_blur: glow::Program,
    program_composite: glow::Program,
    vao: glow::VertexArray,
    tex_src: glow::Texture,
    tex_tmp: glow::Texture,
    u_blur_src: Option<glow::UniformLocation>,
    u_blur_dir: Option<glow::UniformLocation>,
    u_comp_src: Option<glow::UniformLocation>,
    u_comp_tint: Option<glow::UniformLocation>,
    u_comp_round: Option<glow::UniformLocation>,
    /// 兩遍高斯共用的離屏 FBO：一次建立、全程復用，不再每框每幀 create/delete。
    fbo: glow::Framebuffer,
    /// 抓屏兩張紋理目前尺寸：只有盒子大小變了才重新 tex_image_2d（每幀重分配很貴）。
    tex_size: (u32, u32),
    destroyed: bool,
}

const VS: &str = r#"
#version 330 core
out vec2 v_uv;
void main() {
    vec2 p = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
    v_uv = p;
    gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}
"#;

/// 分离式高斯：一维 9 抽样，方向由 u_dir 决定（像素步长）。
const FS_BLUR: &str = r#"
#version 330 core
in vec2 v_uv;
uniform sampler2D u_src;
uniform vec2 u_dir;
out vec4 out_color;
void main() {
    float w[5] = float[5](0.227027, 0.1945946, 0.1216216, 0.054054, 0.016216);
    vec4 sum = texture(u_src, v_uv) * w[0];
    for (int i = 1; i < 5; ++i) {
        vec2 o = u_dir * float(i);
        sum += texture(u_src, v_uv + o) * w[i];
        sum += texture(u_src, v_uv - o) * w[i];
    }
    out_color = sum;
}
"#;

/// 合成：模糊纹理 + 色调叠加 + 圆角遮罩（SDF 近似），输出直接写进 framebuffer。
const FS_COMPOSITE: &str = r#"
#version 330 core
in vec2 v_uv;
uniform sampler2D u_src;
uniform vec4 u_tint;
uniform vec4 u_round;
out vec4 out_color;
void main() {
    vec4 base = texture(u_src, v_uv);
    vec3 rgb = mix(base.rgb, u_tint.rgb, u_tint.a);
    float alpha = u_round.w;
    // 圆角：矩形 SDF，u_round.xy = half size, u_round.z = radius（像素）
    vec2 half = max(u_round.xy, vec2(1.0));
    vec2 q = abs(v_uv * 2.0 - 1.0) * half;
    vec2 d = q - half + u_round.z;
    float sd = length(max(d, 0.0)) + min(max(d.x, d.y), 0.0) - u_round.z;
    float mask = 1.0 - smoothstep(-1.0, 1.0, sd);
    out_color = vec4(rgb, alpha * mask);
}
"#;

fn compile(gl: &glow::Context, kind: u32, src: &str) -> Result<glow::Shader, String> {
    let sh = unsafe { gl.create_shader(kind)? };
    unsafe {
        gl.shader_source(sh, src);
        gl.compile_shader(sh);
        if !gl.get_shader_compile_status(sh) {
            let log = gl.get_shader_info_log(sh);
            gl.delete_shader(sh);
            return Err(format!("glass shader compile: {}", log));
        }
    }
    Ok(sh)
}

fn link(gl: &glow::Context, vs_src: &str, fs_src: &str) -> Result<glow::Program, String> {
    let vs = compile(gl, glow::VERTEX_SHADER, vs_src)?;
    // 片元著色器编译失败时 vs 已建好，必须清掉，不能留到关窗。
    let fs = match compile(gl, glow::FRAGMENT_SHADER, fs_src) {
        Ok(sh) => sh,
        Err(e) => { unsafe { gl.delete_shader(vs); } return Err(e); }
    };
    let prog = match unsafe { gl.create_program() } {
        Ok(p) => p,
        Err(e) => {
            unsafe { gl.delete_shader(vs); gl.delete_shader(fs); }
            return Err(e);
        }
    };
    unsafe {
        gl.attach_shader(prog, vs);
        gl.attach_shader(prog, fs);
        gl.link_program(prog);
        if !gl.get_program_link_status(prog) {
            let log = gl.get_program_info_log(prog);
            gl.delete_program(prog);
            gl.delete_shader(vs);
            gl.delete_shader(fs);
            return Err(format!("glass program link: {}", log));
        }
        gl.delete_shader(vs);
        gl.delete_shader(fs);
    }
    Ok(prog)
}

impl GlassGL {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        let program_blur = link(gl, VS, FS_BLUR)?;
        let program_composite = link(gl, VS, FS_COMPOSITE)?;
        unsafe {
            let vao = gl.create_vertex_array()?;
            let tex_src = gl.create_texture()?;
            let tex_tmp = gl.create_texture()?;
            let fbo = gl.create_framebuffer()?;
            for t in [tex_src, tex_tmp] {
                gl.bind_texture(glow::TEXTURE_2D, Some(t));
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            }
            gl.bind_texture(glow::TEXTURE_2D, None);
            Ok(Self {
                u_blur_src: gl.get_uniform_location(program_blur, "u_src"),
                u_blur_dir: gl.get_uniform_location(program_blur, "u_dir"),
                u_comp_src: gl.get_uniform_location(program_composite, "u_src"),
                u_comp_tint: gl.get_uniform_location(program_composite, "u_tint"),
                u_comp_round: gl.get_uniform_location(program_composite, "u_round"),
                program_blur, program_composite, vao, tex_src, tex_tmp, fbo,
                tex_size: (0, 0), destroyed: false,
            })
        }
    }

    pub fn destroy(&mut self, gl: &glow::Context) {
        if self.destroyed { return; }
        unsafe {
            gl.delete_program(self.program_blur);
            gl.delete_program(self.program_composite);
            gl.delete_vertex_array(self.vao);
            gl.delete_texture(self.tex_src);
            gl.delete_texture(self.tex_tmp);
            gl.delete_framebuffer(self.fbo);
        }
        self.destroyed = true;
    }

    /// 抓屏 + 模糊 + 合成。
    ///
    /// `rect_px` 是物理像素、GL 左下原点 (x, y, w, h)；`fb_w/h` 为 framebuffer 真尺寸；
    /// `tint` 为 RGBA（a＝色调覆盖强度）；`round_px` 圆角半径（物理像素）。
    pub fn frost(
        &mut self,
        gl: &glow::Context,
        rect_px: (i32, i32, i32, i32),
        fb_w: u32,
        fb_h: u32,
        blur_radius: f32,
        tint: [f32; 4],
        round_px: f32,
    ) -> Result<(), String> {
        let (rx, ry, rw, rh) = rect_px;
        if rw <= 2 || rh <= 2 || fb_w == 0 || fb_h == 0 { return Ok(()); }
        // 翻頁動畫中盒子會滑出畫面；抓屏矩形必須裁到 framebuffer 內，
        // 否則 copy_tex_sub_image_2d 越界 → GL 錯誤 → 整批毛玻璃失效。
        let (fw, fh) = (fb_w as i32, fb_h as i32);
        let x = rx.max(0).min(fw.saturating_sub(1));
        let y = ry.max(0).min(fh.saturating_sub(1));
        let w = ((rx + rw).min(fw).max(x + 1) - x) as u32;
        let h = ((ry + rh).min(fh).max(y + 1) - y) as u32;
        if w <= 2 || h <= 2 { return Ok(()); }
        let sigma = blur_radius.clamp(0.5, 24.0);
        // 手改 config.json 的坏值不能讓 shader 溢位。
        let tint = [
            tint[0].clamp(0.0, 1.0), tint[1].clamp(0.0, 1.0),
            tint[2].clamp(0.0, 1.0), tint[3].clamp(0.0, 1.0),
        ];
        let round_px = round_px.clamp(0.0, w.min(h) as f32 * 0.5);

        // 保存 GL 状态（egui 之后还要继续画，绝不能破坏它的绑定）。
        let mut prev_fbo: Option<glow::Framebuffer> = None;
        let mut prev_read_fbo: Option<glow::Framebuffer> = None;
        let mut prev_tex: Option<glow::Texture> = None;
        let mut prev_prog: Option<glow::Program> = None;
        let mut prev_vao: Option<glow::VertexArray> = None;
        let mut prev_active_tex: i32 = glow::TEXTURE0 as i32;
        unsafe {
            prev_fbo = gl.get_parameter_framebuffer(glow::DRAW_FRAMEBUFFER_BINDING);
            prev_read_fbo = gl.get_parameter_framebuffer(glow::READ_FRAMEBUFFER_BINDING);
            prev_tex = gl.get_parameter_texture(glow::TEXTURE_BINDING_2D);
            prev_prog = gl.get_parameter_program(glow::CURRENT_PROGRAM);
            prev_vao = gl.get_parameter_vertex_array(glow::VERTEX_ARRAY_BINDING);
            prev_active_tex = gl.get_parameter_i32(glow::ACTIVE_TEXTURE);

            // 1) 抓当前 framebuffer 的这一块到 tex_src。
            // egui 可能画到离屏 FBO，源必须是「当前 draw framebuffer」而非写死默认帧缓冲。
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, prev_fbo);
            // 兩張紋理都必須先分配儲存：tex_tmp 是水平模糊的 FBO 附件，
            // 沒 tex_image_2d 就等於附件不完整 → 模糊 pass 整片讀不到東西。
            // 尺寸不變就復用，避免每幀重新分配兩張紋理。
            if self.tex_size != (w, h) {
                for t in [self.tex_src, self.tex_tmp] {
                    gl.bind_texture(glow::TEXTURE_2D, Some(t));
                    gl.tex_image_2d(
                        glow::TEXTURE_2D, 0, glow::RGBA as i32,
                        w as i32, h as i32, 0, glow::RGBA, glow::UNSIGNED_BYTE, None,
                    );
                }
                self.tex_size = (w, h);
            }
            gl.bind_texture(glow::TEXTURE_2D, Some(self.tex_src));
            gl.copy_tex_sub_image_2d(
                glow::TEXTURE_2D, 0, 0, 0, x, y, w as i32, h as i32,
            );

            gl.bind_vertex_array(Some(self.vao));
            gl.viewport(0, 0, w as i32, h as i32);
            gl.disable(glow::BLEND);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::SCISSOR_TEST);

            // 2) 水平模糊 tex_src → tex_tmp。
            // 離屏 FBO 由 GlassGL 持有複用，避免每框每幀 create/delete（同步開銷大，實機點擊會卡）。
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(self.tex_tmp), 0,
            );
            gl.use_program(Some(self.program_blur));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.tex_src));
            if let Some(u) = &self.u_blur_src { gl.uniform_1_i32(Some(u), 0); }
            if let Some(u) = &self.u_blur_dir { gl.uniform_2_f32(Some(u), sigma / w as f32, 0.0); }
            gl.draw_arrays(glow::TRIANGLES, 0, 3);

            // 3) 竖直模糊 tex_tmp → tex_src（复用 tex_src 作目标）。
            gl.bind_texture(glow::TEXTURE_2D, Some(self.tex_src));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(self.tex_src), 0,
            );
            gl.bind_texture(glow::TEXTURE_2D, Some(self.tex_tmp));
            if let Some(u) = &self.u_blur_dir { gl.uniform_2_f32(Some(u), 0.0, sigma / h as f32); }
            gl.draw_arrays(glow::TRIANGLES, 0, 3);

            // 4) 合成回真 framebuffer（用 scissor 限制到该矩形，viewport 全屏）。
            gl.bind_framebuffer(glow::FRAMEBUFFER, prev_fbo);
            // 合成的三角形 v_uv 是 0..1，必須對應「本塊矩形」而不是整屏。
            // egui_glow 進 callback 前已把 viewport 設成這塊 rect；這裡若改回全屏，
            // 就會採到紋理的錯誤區間（毛玻璃內容錯位、圓角跑偏）。
            gl.viewport(x, y, w as i32, h as i32);
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(x, y, w as i32, h as i32);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.use_program(Some(self.program_composite));
            gl.bind_texture(glow::TEXTURE_2D, Some(self.tex_src));
            if let Some(u) = &self.u_comp_src { gl.uniform_1_i32(Some(u), 0); }
            if let Some(u) = &self.u_comp_tint { gl.uniform_4_f32(Some(u), tint[0], tint[1], tint[2], tint[3]); }
            if let Some(u) = &self.u_comp_round {
                gl.uniform_4_f32(Some(u), w as f32 * 0.5, h as f32 * 0.5, round_px, 1.0);
            }
            gl.draw_arrays(glow::TRIANGLES, 0, 3);

            // 恢复 GL 状态。
            gl.disable(glow::SCISSOR_TEST);
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, prev_read_fbo);
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, prev_fbo);
            gl.use_program(prev_prog);
            gl.bind_vertex_array(prev_vao);
            gl.active_texture(prev_active_tex as u32);
            gl.bind_texture(glow::TEXTURE_2D, prev_tex);
        }
        Ok(())
    }
}
