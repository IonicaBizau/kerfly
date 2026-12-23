//! Opening a window on any computer. Old graphics drivers are the main reason desktop apps die at launch,
//! so Kerfly tries several ways of drawing and remembers the one that worked.
use crate::settings::home;
use crate::ui::App;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Way {
    /// DirectX 12, Metal or Vulkan
    Modern,
    OpenGl,
    /// Drawn by the processor (WARP on Windows, llvmpipe on Linux). Slower, but needs no driver at all.
    Software,
}

const ORDER: [Way; 3] = [Way::Modern, Way::OpenGl, Way::Software];
static HEALTHY: AtomicBool = AtomicBool::new(false);
static WAY: std::sync::OnceLock<Way> = std::sync::OnceLock::new();

impl Way {
    fn name(self) -> &'static str {
        match self {
            Way::Modern => "modern",
            Way::OpenGl => "opengl",
            Way::Software => "software",
        }
    }
    fn parse(s: &str) -> Option<Way> {
        ORDER.into_iter().find(|w| w.name() == s.trim())
    }
}

/// Called every frame; after a few successful ones this way of drawing is trusted for next time.
pub fn healthy(frame: u64) {
    if frame > 3 && !HEALTHY.swap(true, Ordering::Relaxed) {
        if let Some(w) = WAY.get() {
            let _ = crate::doc::write_atomic(&home().join("graphics.txt"), w.name().as_bytes());
        }
        let _ = std::fs::write(home().join("started.flag"), b"ok");
    }
}

fn options(way: Way) -> eframe::NativeOptions {
    let mut o = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Kerfly")
            .with_app_id("kerfly")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([980.0, 600.0])
            .with_drag_and_drop(true)
            .with_icon(Arc::new(icon())),
        renderer: if way == Way::OpenGl { eframe::Renderer::Glow } else { eframe::Renderer::Wgpu },
        centered: true,
        ..Default::default()
    };
    if let egui_wgpu::WgpuSetup::CreateNew(n) = &mut o.wgpu_options.wgpu_setup {
        // Integrated graphics are plenty, and avoid waking (or crashing) a laptop's second GPU.
        n.power_preference = wgpu::PowerPreference::LowPower;
        let software = way == Way::Software;
        n.native_adapter_selector = Some(Arc::new(move |list, surface| {
            let usable = |a: &&wgpu::Adapter| surface.is_none_or(|s| a.is_surface_supported(s));
            let rank = |a: &&wgpu::Adapter| match a.get_info().device_type {
                wgpu::DeviceType::Cpu => if software { 0 } else { 9 },
                wgpu::DeviceType::IntegratedGpu => 1,
                wgpu::DeviceType::DiscreteGpu => 2,
                _ => 3,
            };
            list.iter().filter(usable).min_by_key(rank).cloned().ok_or_else(|| "no usable graphics adapter".into())
        }));
    }
    o
}

/// A simple flame-orange kerf line on a dark tile, drawn in code.
pub fn icon() -> egui::IconData {
    const N: usize = 128;
    let mut rgba = Vec::with_capacity(N * N * 4);
    for y in 0..N {
        for x in 0..N {
            let (fx, fy) = (x as f32 - 63.5, y as f32 - 63.5);
            let q = egui::vec2((fx.abs() - 38.0).max(0.0), (fy.abs() - 38.0).max(0.0)).length();
            let a = (26.0 - q).clamp(0.0, 1.0);
            let beam = fx.abs() < 4.0 && fy < 12.0;
            let spot = fx.hypot(fy - 18.0) < 13.0;
            let line = (fy - 18.0).abs() < 4.0 && fx < 0.0 && fx > -46.0;
            let c = if spot || beam { [255, 236, 214] } else if line { [70, 34, 16] } else { [234, 96, 24] };
            rgba.extend([c[0], c[1], c[2], (a * 255.0) as u8]);
        }
    }
    egui::IconData { rgba, width: N as u32, height: N as u32 }
}

fn install_crash_log() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        use std::io::Write;
        let _ = std::fs::create_dir_all(home());
        let f = home().join("crash.log");
        if std::fs::metadata(&f).is_ok_and(|m| m.len() > 1_000_000) {
            let _ = std::fs::remove_file(&f);
        }
        if let Ok(mut w) = std::fs::OpenOptions::new().create(true).append(true).open(&f) {
            let _ = writeln!(w, "Kerfly {} on {}: {info}\n{}\n", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::backtrace::Backtrace::force_capture());
        }
        default(info);
    }));
}

/// The process the user starts only supervises; the window lives in a child. A graphics driver that takes
/// the whole process down is then just one failed attempt, not a crash the user has to deal with.
pub fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let _ = std::fs::create_dir_all(home());
    if let Some(w) = std::env::var("KERFLY_GRAPHICS").ok().and_then(|w| Way::parse(&w)) {
        install_crash_log();
        let ok = window(w, args.first().map(Into::into));
        std::process::exit(if ok { 0 } else { 3 });
    }
    let good = std::fs::read_to_string(home().join("graphics.txt")).ok().and_then(|s| Way::parse(&s));
    let mut order: Vec<Way> = good.into_iter().collect();
    order.extend(ORDER.into_iter().filter(|w| Some(*w) != good));
    let flag = home().join("started.flag");
    for w in order {
        let _ = std::fs::remove_file(&flag);
        let Ok(exe) = std::env::current_exe() else { break };
        let run = std::process::Command::new(exe).args(&args).env("KERFLY_GRAPHICS", w.name()).status();
        let ran = flag.exists();
        let _ = std::fs::remove_file(&flag);
        match run {
            Ok(s) if s.success() || ran => {
                if !s.success() {
                    // It was working and then died. The design is in the recovery file.
                    message("Kerfly stopped unexpectedly", "Start it again to restore your design. If the laser was burning, switch it off at the machine and check the material first.");
                }
                return;
            }
            Ok(_) => continue,
            Err(_) => break,
        }
    }
    message(
        "Kerfly could not open its window",
        "None of the graphics modes worked on this computer. Installing the latest graphics driver usually fixes this.",
    );
}

fn message(title: &str, text: &str) {
    eprintln!("{title}: {text}");
    rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title(title).set_description(text).show();
}

fn window(way: Way, file: Option<std::path::PathBuf>) -> bool {
    let _ = WAY.set(way);
    let r = eframe::run_native(
        "Kerfly",
        options(way),
        Box::new(move |cc| {
            let mut app = App::new(&cc.egui_ctx);
            if let Some(f) = file {
                app.open_path(&f, None, &cc.egui_ctx);
            }
            Ok(Box::new(app))
        }),
    );
    if let Err(e) = &r {
        eprintln!("{} graphics failed: {e}", way.name());
    }
    r.is_ok()
}
