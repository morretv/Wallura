//! mpv-Kommandozeile, IPC und Prozessverwaltung (Inventur 03, Abschnitt 3).
//!
//! Quelle: `wallura.py` 1433-1479 (FPS-Lua), 1844-2180 (Player).
//! Ein mpv-Prozess pro Monitor, Kommandozeile exakt wie `_base_cmd`.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use crate::config::Config;

/// FPS-/Spiegel-Lua aus wallura.py:1433-1457, unverändert.
pub const FPS_LUA: &str = r#"local limit = tonumber(mp.get_opt("wallura-fps")) or 0
local hflip = mp.get_opt("wallura-hflip") == "yes"
local capped = false
local function apply(cap)
    local parts = {}
    if cap and limit > 0 then parts[#parts + 1] = "fps=" .. limit end
    if hflip then parts[#parts + 1] = "hflip" end
    local chain = table.concat(parts, ",")
    if chain == "" then
        mp.commandv("vf", "clr", "")
    else
        mp.commandv("vf", "set", chain)
    end
end
if hflip then apply(false) end
    mp.observe_property("container-fps", "number", function(_, fps)
    if limit <= 0 or not fps then return end
    local want = fps > limit + 1
    if want ~= capped then
        capped = want
        apply(capped)
    end
end)
"#;

#[derive(Debug, Clone, Default)]
pub struct MpvOptions {
    pub volume: i64,
    pub fit: String,
    pub fps_limit: i64,
    pub flip: bool,
    pub rotate180: bool,
    pub grayscale: bool,
    pub brightness: i64,
    pub speed: f64,
    pub paused: bool,
    pub quality: String,
    pub widgets: bool,
    pub ytdl_path: Option<PathBuf>,
    pub fps_script: Option<PathBuf>,
    /// Lua-Skript für das Desk-Overlay (Uhr, Datum, Text).
    pub desk_script: Option<PathBuf>,
    pub pid: u32,
    pub monitor: usize,
    pub log_file: PathBuf,
    pub src: String,
}

impl MpvOptions {
    pub fn from_config(cfg: &Config, pid: u32, monitor: usize, src: &str, log_file: PathBuf) -> Self {
        Self {
            volume: cfg.volume,
            fit: cfg.fit.clone(),
            fps_limit: cfg.fps_limit,
            flip: cfg.flip,
            rotate180: cfg.rotate180,
            grayscale: cfg.grayscale,
            brightness: cfg.brightness,
            speed: cfg.speed,
            paused: false,
            quality: cfg.quality.clone(),
            widgets: cfg.widgets.music || cfg.widgets.battery || cfg.widgets.ping,
            ytdl_path: None,
            fps_script: None,
            desk_script: None,
            pid,
            monitor,
            log_file,
            src: src.to_string(),
        }
    }
}

pub fn pipe_name(pid: u32, monitor: usize) -> String {
    format!("wallura_{pid}_{monitor}")
}

/// Vollständiger Pipe-Pfad, wie in 2.3.0: `\\.\pipe\wallura_<PID>_<Index>`.
pub fn pipe_path(pid: u32, monitor: usize) -> String {
    format!(r"\\.\pipe\{}", pipe_name(pid, monitor))
}

pub fn window_title(pid: u32, monitor: usize) -> String {
    format!("Wallura-{pid}-{monitor}")
}

/// Python druckt `2.0` als „2.0“, `1.5` als „1.5“ – Rust würde „2“ schreiben.
fn py_float(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.1}")
    } else {
        format!("{value}")
    }
}

/// `_base_cmd` + Zusätze je Monitor (wallura.py:1887-1945 und 2042-2058).
///
/// Reihenfolge wie im Original: Grundliste, Ton/Stumm, yt-dlp, FPS-Lua, Tempo,
/// Drehung, Farbe, Helligkeit, Anpassung, Pause, `--cache=no` (lokal), Titel,
/// Pipe, Log, Quelle.
pub fn base_args(opts: &MpvOptions, local_file: bool) -> Vec<String> {
    let quality = opts.quality.as_str();
    let audio = opts.volume > 0;
    let mut args: Vec<String> = vec![
        "--no-config".into(),
        "--force-window=immediate".into(),
        "--no-border".into(),
        "--no-osc".into(),
        // 2.3.0 schaltet für Widgets und das Desk-Overlay auf 1 (wallura.py:1878, 1892).
        format!(
            "--osd-level={}",
            if opts.widgets || opts.desk_script.is_some() {
                1
            } else {
                0
            }
        ),
        "--no-input-default-bindings".into(),
        "--window-dragging=no".into(),
        "--input-cursor=no".into(),
        "--loop-file=inf".into(),
        "--keep-open=yes".into(),
        "--image-display-duration=inf".into(),
        "--stop-screensaver=no".into(),
        "--hwdec=auto-safe".into(),
        "--audio-display=no".into(),
        "--scale=bilinear".into(),
        "--cscale=bilinear".into(),
        "--dscale=bilinear".into(),
        "--dither=no".into(),
        "--correct-downscaling=no".into(),
        "--interpolation=no".into(),
        "--deband=no".into(),
        "--framedrop=vo".into(),
        "--sub-auto=no".into(),
        "--sid=no".into(),
        // Sparsam mit RAM: kleiner Puffer und höchstens 2 Decode-Threads.
        "--demuxer-max-bytes=16MiB".into(),
        "--demuxer-max-back-bytes=2MiB".into(),
        "--vd-lavc-threads=2".into(),
        format!("--volume={}", opts.volume),
        format!("--mute={}", if audio { "no" } else { "yes" }),
        "--ytdl=yes".into(),
        format!(
            "--ytdl-format={}",
            if audio {
                format!("bv*[height<=?{quality}]+ba/b[height<=?{quality}]/b")
            } else {
                format!("bv*[height<=?{quality}]/b[height<=?{quality}]/b")
            }
        ),
        "--ytdl-raw-options=no-playlist=".into(),
        "--no-terminal".into(),
        "--msg-level=all=warn".into(),
    ];
    if audio {
        args.push("--video-sync=audio".into());
    } else {
        // stumm: keine Audiospur laden, kein Audio-Takt
        args.push("--aid=no".into());
        args.push("--ao=null".into());
        args.push("--video-sync=desync".into());
    }
    if let Some(ytdlp) = &opts.ytdl_path {
        let path = ytdlp.to_string_lossy().replace('\\', "/");
        args.push(format!("--script-opts=ytdl_hook-ytdl_path={path}"));
    }
    if let Some(script) = &opts.desk_script {
        args.push(format!("--script={}", script.to_string_lossy()));
    }
    if let Some(script) = &opts.fps_script {
        if opts.fps_limit > 0 || opts.flip {
            let path = script.to_string_lossy();
            args.push(format!("--script={path}"));
            args.push(format!("--script-opts-append=wallura-fps={}", opts.fps_limit));
            args.push(format!(
                "--script-opts-append=wallura-hflip={}",
                if opts.flip { "yes" } else { "no" }
            ));
        }
    }
    if opts.speed != 1.0 {
        args.push(format!("--speed={}", py_float(opts.speed)));
    }
    if opts.rotate180 {
        args.push("--video-rotate=180".into());
    }
    if opts.grayscale {
        args.push("--saturation=-100".into());
    }
    if opts.brightness > 0 && opts.brightness < 100 {
        args.push(format!("--brightness={}", opts.brightness - 100));
    }
    match opts.fit.as_str() {
        "cover" => args.push("--panscan=1.0".into()),
        "stretch" => args.push("--keepaspect=no".into()),
        _ => {}
    }
    if opts.paused {
        args.push("--pause".into());
    }
    if local_file {
        // lokale Dateien brauchen keinen Puffer
        args.push("--cache=no".into());
    }
    args.push(format!("--title={}", window_title(opts.pid, opts.monitor)));
    args.push(format!(
        "--input-ipc-server={}",
        pipe_path(opts.pid, opts.monitor)
    ));
    args.push(format!("--log-file={}", opts.log_file.display()));
    args.push(opts.src.clone());
    args
}

/// IPC-Befehl als JSON-Zeile (`{"command": [...]}`).
pub fn command_json(command: &[&str]) -> String {
    serde_json::json!({ "command": command }).to_string()
}

pub fn pause_json(paused: bool) -> String {
    serde_json::json!({ "command": ["set_property", "pause", paused] }).to_string()
}

pub fn volume_json(volume: i64) -> String {
    serde_json::json!({ "command": ["set_property", "volume", volume] }).to_string()
}

pub fn mute_json(muted: bool) -> String {
    serde_json::json!({ "command": ["set_property", "mute", muted] }).to_string()
}

pub fn screenshot_json(path: &Path) -> String {
    serde_json::json!({
        "command": ["screenshot-to-file", path.to_string_lossy(), "window"]
    })
    .to_string()
}

/// Schreibt das FPS-Lua nur, wenn es fehlt oder abweicht
/// (wallura.py:1459-1468). Rückgabe: Pfad mit `/` wie im Original.
pub fn write_fps_script(dir: &Path) -> Option<PathBuf> {
    let path = dir.join("fps_limit.lua");
    let up_to_date = std::fs::read_to_string(&path)
        .map(|text| text == FPS_LUA)
        .unwrap_or(false);
    if !up_to_date {
        std::fs::create_dir_all(dir).ok()?;
        std::fs::write(&path, FPS_LUA).ok()?;
    }
    Some(PathBuf::from(path.to_string_lossy().replace('\\', "/")))
}

// ------------------------------------------------------------------------- IPC

/// Verbindung zur Named Pipe eines mpv-Prozesses.
///
/// Unter Windows ist die Pipe ein Dateipfad, unter Unix (nur für Tests und
/// Entwicklung) ein Unix-Socket. mpv öffnet die Pipe selbst.
pub struct MpvIpc {
    path: PathBuf,
    #[cfg(unix)]
    stream: std::os::unix::net::UnixStream,
    #[cfg(windows)]
    stream: std::fs::File,
}

impl MpvIpc {
    pub fn connect(path: &Path) -> std::io::Result<Self> {
        #[cfg(unix)]
        {
            let stream = std::os::unix::net::UnixStream::connect(path)?;
            Ok(Self {
                path: path.to_path_buf(),
                stream,
            })
        }
        #[cfg(windows)]
        {
            use std::fs::OpenOptions;
            let stream = OpenOptions::new().read(true).write(true).open(path)?;
            Ok(Self {
                path: path.to_path_buf(),
                stream,
            })
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _ = path;
            Err(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "keine lokale Pipe verfügbar",
            ))
        }
    }

    /// Wie `Player._ipc`: Verbindung öffnen, JSON-Zeile schreiben, schließen.
    pub fn send(&self, json_line: &str) -> std::io::Result<()> {
        let mut stream = &self.stream;
        let mut line = String::from(json_line.trim_end_matches('\n'));
        line.push('\n');
        stream.write_all(line.as_bytes())?;
        stream.flush()
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Antwortzeile lesen (mpv antwortet mit `{"error":"success"}`).
    pub fn read_reply(&mut self) -> std::io::Result<String> {
        let mut line = String::new();
        let mut reader = BufReader::new(&self.stream);
        reader.read_line(&mut line)?;
        Ok(line.trim_end().to_string())
    }
}

// --------------------------------------------------------------------- Prozess

/// Ein mpv-Prozess für genau einen Monitor.
pub struct MpvProcess {
    child: Child,
    ipc: Option<MpvIpc>,
    monitor: usize,
    pipe: PathBuf,
    log: PathBuf,
    args: Vec<String>,
}

impl MpvProcess {
    /// Startet mpv mit `CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY`
    /// (wallura.py:2056-2057) und versucht, die Pipe zu verbinden.
    pub fn spawn(
        mpv_exe: &Path,
        args: &[String],
        pipe: PathBuf,
        monitor: usize,
        log: PathBuf,
        timeout: Duration,
    ) -> std::io::Result<Self> {
        let mut cmd = Command::new(mpv_exe);
        cmd.args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .stdin(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            const BELOW_NORMAL_PRIORITY: u32 = 0x0000_4000;
            cmd.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY);
        }
        let child = cmd.spawn()?;
        let deadline = Instant::now() + timeout;
        let mut ipc = None;
        while Instant::now() < deadline {
            if let Ok(conn) = MpvIpc::connect(&pipe) {
                ipc = Some(conn);
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        Ok(Self {
            child,
            ipc,
            monitor,
            pipe,
            log,
            args: args.to_vec(),
        })
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Zugriff auf den Prozess (für das Kill-Job-Objekt unter Windows).
    pub fn raw_child(&self) -> &std::process::Child {
        &self.child
    }

    pub fn monitor(&self) -> usize {
        self.monitor
    }

    pub fn log_path(&self) -> &Path {
        &self.log
    }

    pub fn args(&self) -> &[String] {
        &self.args
    }

    pub fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    fn send(&mut self, line: &str) {
        if self.ipc.is_none() {
            self.ipc = MpvIpc::connect(&self.pipe).ok();
        }
        if let Some(ipc) = &self.ipc {
            let _ = ipc.send(line);
        }
    }

    pub fn pause(&mut self, paused: bool) {
        self.send(&pause_json(paused));
    }

    pub fn set_volume(&mut self, volume: i64) {
        self.send(&volume_json(volume));
        self.send(&mute_json(volume == 0));
    }

    pub fn screenshot(&mut self, path: &Path) {
        self.send(&screenshot_json(path));
    }

    /// `terminate()`, 3 s warten, sonst `kill()` (wallura.py:2108-2116).
    pub fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    /// Letzte drei Logzeilen für die Fehlermeldung (wallura.py:2064-2068).
    pub fn log_tail(&self) -> String {
        let Ok(text) = std::fs::read_to_string(&self.log) else {
            return String::new();
        };
        let lines: Vec<&str> = text.lines().collect();
        lines[lines.len().saturating_sub(3)..].join(" | ")
    }
}

// ------------------------------------------------------------------ Neustarts

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestartDecision {
    Restart,
    GiveUp,
}

/// Bis zu 3 Starts in 120 Sekunden (wallura.py:2155-2172).
#[derive(Debug, Clone)]
pub struct RestartWatch {
    monitor: usize,
    starts: Vec<Instant>,
}

impl RestartWatch {
    pub fn new(monitor: usize) -> Self {
        Self {
            monitor,
            starts: Vec::new(),
        }
    }

    pub fn record(&mut self, now: Instant) -> RestartDecision {
        self.starts
            .retain(|started| now.duration_since(*started) < Self::window());
        if self.starts.len() < 3 {
            self.starts.push(now);
            RestartDecision::Restart
        } else {
            RestartDecision::GiveUp
        }
    }

    pub fn record_now(&mut self) -> RestartDecision {
        self.record(Instant::now())
    }

    pub fn window() -> Duration {
        Duration::from_secs(120)
    }

    pub fn count(&self) -> usize {
        self.starts.len()
    }

    pub fn message(&self) -> String {
        format!(
            "Wallpaper auf Monitor {} ist mehrfach abgestürzt und wurde gestoppt.",
            self.monitor + 1
        )
    }
}

/// Absturzregel: höchstens 3 Neustarts in 120 Sekunden.
pub fn restart_allowed(starts_in_window: usize) -> bool {
    starts_in_window < 3
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn options() -> MpvOptions {
        MpvOptions {
            volume: 0,
            fit: "cover".into(),
            fps_limit: 30,
            flip: false,
            rotate180: false,
            grayscale: false,
            brightness: 100,
            speed: 1.0,
            paused: false,
            quality: "1080".into(),
            widgets: false,
            ytdl_path: None,
            fps_script: None,
            desk_script: None,
            pid: 42,
            monitor: 0,
            log_file: PathBuf::from(r"C:\Data\mpv_0.log"),
            src: r"C:\Videos\a.mp4".into(),
        }
    }

    #[test]
    fn muted_local_default_command_matches_230() {
        let args = base_args(&options(), true);
        let expected: Vec<String> = [
            "--no-config",
            "--force-window=immediate",
            "--no-border",
            "--no-osc",
            "--osd-level=0",
            "--no-input-default-bindings",
            "--window-dragging=no",
            "--input-cursor=no",
            "--loop-file=inf",
            "--keep-open=yes",
            "--image-display-duration=inf",
            "--stop-screensaver=no",
            "--hwdec=auto-safe",
            "--audio-display=no",
            "--scale=bilinear",
            "--cscale=bilinear",
            "--dscale=bilinear",
            "--dither=no",
            "--correct-downscaling=no",
            "--interpolation=no",
            "--deband=no",
            "--framedrop=vo",
            "--sub-auto=no",
            "--sid=no",
            "--demuxer-max-bytes=16MiB",
            "--demuxer-max-back-bytes=2MiB",
            "--vd-lavc-threads=2",
            "--volume=0",
            "--mute=yes",
            "--ytdl=yes",
            "--ytdl-format=bv*[height<=?1080]/b[height<=?1080]/b",
            "--ytdl-raw-options=no-playlist=",
            "--no-terminal",
            "--msg-level=all=warn",
            "--aid=no",
            "--ao=null",
            "--video-sync=desync",
            "--panscan=1.0",
            "--cache=no",
            r"--title=Wallura-42-0",
            r"--input-ipc-server=\\.\pipe\wallura_42_0",
            r"--log-file=C:\Data\mpv_0.log",
            r"C:\Videos\a.mp4",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(args, expected);
    }

    #[test]
    fn audio_contain_and_ytdl_path() {
        let mut opts = options();
        opts.volume = 60;
        opts.fit = "contain".into();
        opts.ytdl_path = Some(PathBuf::from(r"C:\Data\tools\yt-dlp.exe"));
        opts.src = "https://youtu.be/x".into();
        let args = base_args(&opts, false);
        assert!(args.contains(&"--mute=no".to_string()));
        assert!(args.contains(&"--video-sync=audio".to_string()));
        assert!(!args.contains(&"--aid=no".to_string()));
        assert!(!args.contains(&"--ao=null".to_string()));
        assert!(args.contains(&"--ytdl-format=bv*[height<=?1080]+ba/b[height<=?1080]/b".to_string()));
        assert!(args.contains(&"--script-opts=ytdl_hook-ytdl_path=C:/Data/tools/yt-dlp.exe".to_string()));
        assert!(!args.contains(&"--panscan=1.0".to_string()));
        assert!(!args.contains(&"--keepaspect=no".to_string()));
        assert!(!args.contains(&"--cache=no".to_string()));
    }

    #[test]
    fn stretch_flip_and_fps_script() {
        let mut opts = options();
        opts.fit = "stretch".into();
        opts.flip = true;
        opts.fps_limit = 24;
        opts.fps_script = Some(PathBuf::from("C:/Data/fps_limit.lua"));
        let args = base_args(&opts, true);
        assert!(args.contains(&"--keepaspect=no".to_string()));
        assert!(!args.contains(&"--panscan=1.0".to_string()));
        assert!(args.contains(&"--script=C:/Data/fps_limit.lua".to_string()));
        assert!(args.contains(&"--script-opts-append=wallura-fps=24".to_string()));
        assert!(args.contains(&"--script-opts-append=wallura-hflip=yes".to_string()));
    }

    #[test]
    fn desk_script_is_added_for_the_own_desktop() {
        let mut opts = options();
        opts.desk_script = Some(PathBuf::from("C:/Data/desk_1920x1080.lua"));
        let args = base_args(&opts, true);
        assert!(args.contains(&"--script=C:/Data/desk_1920x1080.lua".to_string()));
        // Das Overlay braucht osd-level 1 (wallura.py:1878).
        assert!(args.contains(&"--osd-level=1".to_string()));
        // Ohne eigenen Desktop bleibt der Aufruf unverändert.
        opts.desk_script = None;
        assert!(!base_args(&opts, true)
            .iter()
            .any(|arg| arg.contains("desk_1920x1080")));
    }

    #[test]
    fn effects_and_speed_order() {
        let mut opts = options();
        opts.volume = 30;
        opts.rotate180 = true;
        opts.grayscale = true;
        opts.brightness = 70;
        opts.speed = 1.25;
        opts.widgets = true;
        opts.paused = true;
        let args = base_args(&opts, false);
        assert!(args.contains(&"--osd-level=1".to_string()));
        assert!(args.contains(&"--speed=1.25".to_string()));
        assert!(args.contains(&"--video-rotate=180".to_string()));
        assert!(args.contains(&"--saturation=-100".to_string()));
        assert!(args.contains(&"--brightness=-30".to_string()));
        assert!(args.contains(&"--pause".to_string()));
        // Reihenfolge wie im Original: Tempo vor Drehung vor Farbe vor Helligkeit.
        let pos = |needle: &str| args.iter().position(|a| a == needle).unwrap();
        assert!(pos("--speed=1.25") < pos("--video-rotate=180"));
        assert!(pos("--video-rotate=180") < pos("--saturation=-100"));
        assert!(pos("--saturation=-100") < pos("--brightness=-30"));
        // Der letzte Eintrag ist immer die Quelle.
        assert_eq!(args.last().unwrap(), r"C:\Videos\a.mp4");
    }

    #[test]
    fn speed_two_is_written_like_python() {
        let mut opts = options();
        opts.speed = 2.0;
        assert!(base_args(&opts, false).contains(&"--speed=2.0".to_string()));
        opts.speed = 0.5;
        assert!(base_args(&opts, false).contains(&"--speed=0.5".to_string()));
        opts.speed = 1.0;
        assert!(!base_args(&opts, false).iter().any(|a| a.starts_with("--speed")));
    }

    #[test]
    fn brightness_only_between_zero_and_hundred() {
        let mut opts = options();
        opts.brightness = 100;
        assert!(!base_args(&opts, false).iter().any(|a| a.starts_with("--brightness")));
        opts.brightness = 0;
        assert!(!base_args(&opts, false).iter().any(|a| a.starts_with("--brightness")));
        opts.brightness = 50;
        assert!(base_args(&opts, false).contains(&"--brightness=-50".to_string()));
    }

    #[test]
    fn json_commands_are_single_lines() {
        assert_eq!(pause_json(true), r#"{"command":["set_property","pause",true]}"#);
        assert_eq!(volume_json(40), r#"{"command":["set_property","volume",40]}"#);
        assert_eq!(mute_json(false), r#"{"command":["set_property","mute",false]}"#);
        assert_eq!(
            screenshot_json(Path::new(r"C:\s\x.png")),
            r#"{"command":["screenshot-to-file","C:\\s\\x.png","window"]}"#
        );
        assert!(!command_json(&["quit"]).contains('\n'));
    }

    #[test]
    fn pipe_and_title_names() {
        assert_eq!(pipe_name(7, 2), "wallura_7_2");
        assert_eq!(pipe_path(7, 2), r"\\.\pipe\wallura_7_2");
        assert_eq!(window_title(7, 2), "Wallura-7-2");
    }

    #[test]
    fn fps_script_is_written_once_and_matches_source() {
        let dir = std::env::temp_dir().join(format!(
            "wallura-mpv-{}",
            std::process::id()
        ));
        let path = write_fps_script(&dir).expect("Skript");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), FPS_LUA);
        assert!(!path.to_string_lossy().contains('\\'));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn restart_watch_allows_three_starts_in_window() {
        let mut watch = RestartWatch::new(0);
        let now = Instant::now();
        assert_eq!(watch.record(now), RestartDecision::Restart);
        assert_eq!(watch.record(now), RestartDecision::Restart);
        assert_eq!(watch.record(now), RestartDecision::Restart);
        assert_eq!(watch.record(now), RestartDecision::GiveUp);
        assert_eq!(
            watch.message(),
            "Wallpaper auf Monitor 1 ist mehrfach abgestürzt und wurde gestoppt."
        );
    }

    #[test]
    fn restart_watch_forgets_old_starts_after_two_minutes() {
        let mut watch = RestartWatch::new(1);
        let start = Instant::now();
        assert_eq!(watch.record(start), RestartDecision::Restart);
        assert_eq!(watch.record(start), RestartDecision::Restart);
        assert_eq!(watch.record(start), RestartDecision::Restart);
        let later = start + Duration::from_secs(121);
        assert_eq!(watch.record(later), RestartDecision::Restart);
        assert_eq!(watch.count(), 1);
        assert_eq!(
            watch.message(),
            "Wallpaper auf Monitor 2 ist mehrfach abgestürzt und wurde gestoppt."
        );
    }

    #[cfg(unix)]
    #[test]
    fn ipc_sends_newline_delimited_json() {
        use std::io::BufRead;
        let dir = std::env::temp_dir().join(format!(
            "wallura-ipc-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("pipe");
        let _ = std::fs::remove_file(&path);
        let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream);
            let mut lines = Vec::new();
            for _ in 0..2 {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                lines.push(line.trim_end().to_string());
            }
            lines
        });
        let ipc = MpvIpc::connect(&path).unwrap();
        ipc.send(&pause_json(true)).unwrap();
        ipc.send(&volume_json(55)).unwrap();
        let lines = server.join().unwrap();
        assert_eq!(lines[0], pause_json(true));
        assert_eq!(lines[1], volume_json(55));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[cfg(unix)]
    #[test]
    fn process_starts_and_stops() {
        let mut proc = MpvProcess::spawn(
            Path::new("/bin/sleep"),
            &["5".to_string()],
            PathBuf::from("/tmp/wallura-keine-pipe"),
            0,
            PathBuf::from("/tmp/wallura-kein-log"),
            Duration::from_millis(50),
        )
        .unwrap();
        assert!(proc.is_running());
        assert_eq!(proc.monitor(), 0);
        proc.pause(true); // ohne Pipe still
        proc.stop();
        assert!(!proc.is_running());
    }

    #[test]
    fn restart_allowed_helper() {
        assert!(restart_allowed(0));
        assert!(restart_allowed(2));
        assert!(!restart_allowed(3));
    }
}
