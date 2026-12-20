use eframe::egui;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};

#[derive(Clone)]
struct Video {
    url: String,
    title: String,
    channel: String,
    duration: String,
    views: String,
}

enum Msg {
    Results(Vec<Video>),
    Error(String),
}

struct App {
    query: String,
    results: Vec<Video>,
    status: String,
    searching: bool,
    quality: Quality,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
}

#[derive(PartialEq, Clone, Copy)]
enum Quality {
    P360,
    P720,
    P1080,
    AudioOnly,
}

impl Quality {
    fn label(self) -> &'static str {
        match self {
            Quality::P360 => "360p (lowest data)",
            Quality::P720 => "720p",
            Quality::P1080 => "1080p",
            Quality::AudioOnly => "Audio only",
        }
    }
    fn ytdl_format(self) -> &'static str {
        match self {
            Quality::P360 => "bestvideo[height<=360]+bestaudio/best[height<=360]",
            Quality::P720 => "bestvideo[height<=720]+bestaudio/best[height<=720]",
            Quality::P1080 => "bestvideo[height<=1080]+bestaudio/best[height<=1080]",
            Quality::AudioOnly => "bestaudio",
        }
    }
}

impl App {
    fn new() -> Self {
        let (tx, rx) = channel();
        Self {
            query: String::new(),
            results: Vec::new(),
            status: "Type a search, or paste a video link, then press Enter.".into(),
            searching: false,
            quality: Quality::P720,
            tx,
            rx,
        }
    }

    fn submit(&mut self, ctx: &egui::Context) {
        let q = self.query.trim().to_string();
        if q.is_empty() {
            return;
        }
        if q.starts_with("http://") || q.starts_with("https://") {
            self.play(&q);
            return;
        }
        self.searching = true;
        self.status = format!("Searching for \"{q}\" ...");
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let msg = match search(&q) {
                Ok(v) => Msg::Results(v),
                Err(e) => Msg::Error(e),
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
    }

    fn play(&mut self, url: &str) {
        let mut cmd = Command::new("mpv");
        cmd.arg(format!("--ytdl-format={}", self.quality.ytdl_format()))
            .arg("--force-window=immediate")
            .arg("--cache=yes")
            .arg(url)
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if self.quality == Quality::AudioOnly {
            cmd.arg("--no-video");
        }
        match cmd.spawn() {
            Ok(_) => self.status = "Playing in mpv. Close the mpv window to stop.".into(),
            Err(e) => {
                self.status = format!(
                    "Could not start mpv ({e}). Install mpv and make sure it is on your PATH."
                )
            }
        }
    }
}

fn search(query: &str) -> Result<Vec<Video>, String> {
    let mut child = Command::new("yt-dlp")
        .args(["--flat-playlist", "--dump-json", "--no-warnings"])
        .arg(format!("ytsearch20:{query}"))
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Could not start yt-dlp ({e}). Install yt-dlp and put it on your PATH."))?;

    let stdout = child.stdout.take().ok_or("no output from yt-dlp")?;
    let mut out = Vec::new();
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) else {
            continue;
        };
        let id = v["id"].as_str().unwrap_or_default();
        if id.is_empty() {
            continue;
        }
        let secs = v["duration"].as_f64().unwrap_or(0.0) as u64;
        let duration = if secs == 0 {
            "live/unknown".to_string()
        } else if secs >= 3600 {
            format!("{}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60)
        } else {
            format!("{}:{:02}", secs / 60, secs % 60)
        };
        let views = match v["view_count"].as_u64() {
            Some(n) if n >= 1_000_000 => format!("{:.1}M views", n as f64 / 1e6),
            Some(n) if n >= 1_000 => format!("{:.1}K views", n as f64 / 1e3),
            Some(n) => format!("{n} views"),
            None => String::new(),
        };
        out.push(Video {
            url: format!("https://www.youtube.com/watch?v={id}"),
            title: v["title"].as_str().unwrap_or("(untitled)").to_string(),
            channel: v["channel"]
                .as_str()
                .or_else(|| v["uploader"].as_str())
                .unwrap_or("")
                .to_string(),
            duration,
            views,
        });
    }
    let _ = child.wait();
    if out.is_empty() {
        Err("No results (or yt-dlp failed). Try updating yt-dlp.".into())
    } else {
        Ok(out)
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        while let Ok(m) = self.rx.try_recv() {
            self.searching = false;
            match m {
                Msg::Results(v) => {
                    self.status = format!("{} results. Click one to play.", v.len());
                    self.results = v;
                }
                Msg::Error(e) => self.status = e,
            }
        }

        egui::Panel::top("top").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut self.query)
                        .hint_text("Search or paste a link")
                        .desired_width(ui.available_width() - 90.0),
                );
                let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (ui.button("Search").clicked() || enter) && !self.searching {
                    self.submit(&ctx);
                }
            });
            ui.horizontal(|ui| {
                ui.label("Quality:");
                egui::ComboBox::from_id_salt("quality")
                    .selected_text(self.quality.label())
                    .show_ui(ui, |ui| {
                        for q in [Quality::P360, Quality::P720, Quality::P1080, Quality::AudioOnly] {
                            ui.selectable_value(&mut self.quality, q, q.label());
                        }
                    });
            });
            ui.add_space(4.0);
        });

        egui::Panel::bottom("status").show(ui, |ui| {
            ui.label(&self.status);
        });

        let mut to_play: Option<String> = None;
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                for v in &self.results {
                    let line = format!(
                        "{}\n{}  •  {}  •  {}",
                        v.title, v.channel, v.duration, v.views
                    );
                    if ui
                        .add_sized([ui.available_width(), 44.0], egui::Button::new(line).wrap())
                        .clicked()
                    {
                        to_play = Some(v.url.clone());
                    }
                }
            });
        });
        if let Some(u) = to_play {
            self.play(&u);
        }
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([760.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native(
        "rustube",
        options,
        Box::new(|_cc| Ok(Box::new(App::new()))),
    )
}
