//! Probe: the kit's Direct2D painter draws on our Direct3D 11 device while FFmpeg
//! decodes on it from another thread. It says how long a paint takes on the CPU
//! and whether anything failed.
//!
//! `cargo build --release -p spectrifex-platform --example probe_kit`, then
//! `powershell -File tools/run_with_ffmpeg.ps1 target/release/examples/probe_kit.exe
//! <file>`

#[cfg(windows)]
mod common;
#[cfg(windows)]
#[path = "common/decode.rs"]
mod decode;

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [path] = args.as_slice() else {
        eprintln!("usage: probe_kit <file>");
        std::process::exit(2);
    };
    if let Err(error) = probe::run(path) {
        eprintln!("{path}: {error}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
mod probe {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::thread;
    use std::time::Instant;

    use fx_ui::draw::{DrawList, Font, Rect, Rgba, TextRun, Weight};
    use fx_win::Painter;
    use windows::Win32::Graphics::Direct3D11::{
        D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_TEXTURE2D_DESC, ID3D11Device,
        ID3D11Texture2D,
    };
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
    use windows::Win32::System::Threading::GetCurrentThread;
    use windows::Win32::System::WindowsProgramming::QueryThreadCycleTime;

    use crate::decode::{Decoder, create_device};

    const PAINTS: usize = 10_000;

    pub fn run(path: &str) -> Result<(), String> {
        let (device, context) = create_device()?;
        let stop = Arc::new(AtomicBool::new(false));
        let decoded = Arc::new(AtomicU64::new(0));
        let (path, on) = (path.to_string(), device.clone());
        let (stopped, counted) = (Arc::clone(&stop), Arc::clone(&decoded));
        let decoding = thread::scope(|scope| {
            let target = target(&device)?;
            let mut painter = Painter::new(&device, None)?;
            let worker = scope.spawn(move || -> Result<(), String> {
                let mut decoder = Decoder::open(&path, &on)?;
                while !stopped.load(Ordering::Relaxed) {
                    if decoder.next_frame()?.is_none() {
                        decoder = Decoder::open(&path, &on)?;
                        continue;
                    }
                    counted.fetch_add(1, Ordering::Relaxed);
                }
                Ok(())
            });
            let painted = paint(&mut painter, &target, &context);
            stop.store(true, Ordering::Relaxed);
            let decoding = worker.join().map_err(|_| "the decoder thread panicked")?;
            report(painted?, decoded.load(Ordering::Relaxed));
            Ok::<_, String>(decoding)
        })?;
        // SAFETY: a plain question to a live device.
        unsafe { device.GetDeviceRemovedReason() }.map_err(|e| format!("device lost: {e}"))?;
        decoding
    }

    fn target(device: &ID3D11Device) -> Result<ID3D11Texture2D, String> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: 1920,
            Height: 1080,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            ..Default::default()
        };
        let mut texture = None;
        // SAFETY: a full description and a place for the texture.
        unsafe { device.CreateTexture2D(&desc, None, Some(&mut texture)) }
            .map_err(|e| format!("CreateTexture2D: {e}"))?;
        texture.ok_or_else(|| "no texture".into())
    }

    /// Something like the card: panels, a bar and texts, one of which changes.
    fn card(list: &mut DrawList, at: usize) {
        let ink = Rgba::hex(0x00F4_F8FA);
        let panel = Rgba::hex(0x000D_1822);
        list.clear();
        list.fill(Rect::new(0, 0, 1920, 56), panel);
        list.fill(Rect::new(448, 954, 1024, 102), panel);
        list.fill(Rect::new(464, 970, at as i32 % 992, 4), ink);
        let font = Font::ui(18, Weight::SemiBold).tabular();
        let time = format!("00:{:02}:{:02}", at / 60 % 60, at % 60);
        list.text(
            Rect::new(464, 1000, 120, 30),
            &time,
            TextRun::new(font, ink),
        );
        for (i, label) in ["SPECTRIFEX", "1.0x", "00:30:00", "-5", "+5"]
            .iter()
            .enumerate()
        {
            let x = 600 + 120 * i as i32;
            list.text(Rect::new(x, 1000, 110, 30), label, TextRun::new(font, ink));
        }
    }

    /// CPU cycles this thread has used.
    fn cycles() -> Result<u64, String> {
        let mut used = 0;
        // SAFETY: the pseudo handle of this thread and a place for the count.
        unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut used) }
            .map_err(|e| format!("QueryThreadCycleTime: {e}"))?;
        Ok(used)
    }

    /// Cycles in a microsecond, counted while spinning.
    fn cycles_per_us() -> Result<u64, String> {
        let (from, started) = (cycles()?, Instant::now());
        while started.elapsed().as_millis() < 200 {
            std::hint::spin_loop();
        }
        Ok((cycles()? - from) / started.elapsed().as_micros() as u64)
    }

    /// Microseconds each paint took: on the clock, and of CPU.
    fn paint(
        painter: &mut Painter,
        target: &ID3D11Texture2D,
        context: &windows::Win32::Graphics::Direct3D11::ID3D11DeviceContext,
    ) -> Result<(Vec<u64>, Vec<u64>), String> {
        let rate = cycles_per_us()?.max(1);
        let mut cpu = Vec::with_capacity(PAINTS);
        let mut list = DrawList::default();
        let mut times = Vec::with_capacity(PAINTS);
        for at in 0..PAINTS {
            card(&mut list, at);
            let (from, started) = (cycles()?, Instant::now());
            painter.paint(&list, target, Some(Rgba::default()))?;
            times.push(started.elapsed().as_micros() as u64);
            cpu.push((cycles()? - from) / rate);
            // SAFETY: a live context. It sends the work on its way, as a present would.
            unsafe { context.Flush() };
        }
        Ok((times, cpu))
    }

    fn report((clock, cpu): (Vec<u64>, Vec<u64>), decoded: u64) {
        println!("{decoded} frames decoded meanwhile");
        spread("on the clock", clock);
        spread("of CPU", cpu);
    }

    fn spread(name: &str, mut times: Vec<u64>) {
        times.sort_unstable();
        let at = |percent: usize| times.get(times.len() * percent / 100).copied();
        println!(
            "{name}: {} paints | p50 {:?} us | p99 {:?} us | max {:?} us",
            times.len(),
            at(50),
            at(99),
            times.last()
        );
    }
}
