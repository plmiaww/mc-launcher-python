use eframe::egui;
use rusty_launcher::{
    config::Config,
    launcher::{Loader, ProgressReporter},
    mojang::{build_command, ensure_installed, load_client_json, LaunchOptions},
    util::{offline_uuid, validate_username},
    Result,
};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Mutex;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([980.0, 660.0])
            .with_min_inner_size([860.0, 540.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Rusty Launcher",
        options,
        Box::new(|_cc| Ok(Box::new(LauncherApp::new()))),
    )
}

struct LauncherApp {
    config: Config,
    game_dir: PathBuf,
    progress: Arc<Mutex<ProgressReporter>>,
    logs: Vec<String>,
    status: String,
    installing: bool,
    version_list: Vec<String>,
    selected_version_idx: usize,
    loader: Loader,
    ram_gb: u32,
    java_path: String,
    show_only_installed: bool,
    task: Option<tokio::task::JoinHandle<Result<()>>>,
}

impl LauncherApp {
    fn new() -> Self {
        let config_path = PathBuf::from("config.json");
        let config = Config::load(&config_path);
        let game_dir = PathBuf::from("minecraft_data");

        let loader = match config.loader.as_str() {
            "Fabric" => Loader::Fabric,
            "Forge" => Loader::Forge,
            _ => Loader::Vanilla,
        };

        let version_list = vec![
            "1.21.4".to_string(),
            "1.20.4".to_string(),
            "1.19.4".to_string(),
            "1.18.2".to_string(),
            "1.16.5".to_string(),
            "1.12.2".to_string(),
            "1.8.9".to_string(),
        ];

        let selected_version_idx = version_list
            .iter()
            .position(|v| v == &config.version)
            .unwrap_or(0);

        Self {
            config: config.clone(),
            game_dir,
            progress: Arc::new(Mutex::new(ProgressReporter::new())),
            logs: Vec::new(),
            status: "Gotowy".to_string(),
            installing: false,
            version_list,
            selected_version_idx,
            loader,
            ram_gb: config.ram_gb,
            java_path: "java".to_string(),
            show_only_installed: config.only_installed,
            task: None,
        }
    }

    fn log(&mut self, msg: String) {
        self.logs.push(msg);
        if self.logs.len() > 500 {
            self.logs.remove(0);
        }
    }

    fn save_config(&self) {
        let _ = self.config.save(&PathBuf::from("config.json"));
    }
    fn start_install_and_launch(&mut self, _ctx: egui::Context) {
        if self.installing {
            return;
        }
        if let Err(e) = validate_username(&self.config.username) {
            self.log(format!("Błąd walidacji nicku: {e}"));
            self.status = format!("Błąd: {e}");
            return;
        }

        let version = self.version_list[self.selected_version_idx].clone();
        let username = self.config.username.clone();
        let ram_gb = self.ram_gb;
        let java_path = self.java_path.clone();
        let game_dir = self.game_dir.clone();

        self.installing = true;
        self.status = "Rozpoczynanie instalacji...".to_string();
        self.log(format!(
            "Uruchamianie: wersja={version}, loader={:?}, nick={username}",
            self.loader
        ));

        let task = tokio::spawn(async move {
            let downloader = rusty_launcher::download::Downloader::new()?;
            let rep = ProgressReporter::new();
            rep.status("Pobieranie JSON wersji...");

            let json =
                load_client_json(&downloader, &game_dir, &version, &rep).await?;

            rep.status("Instalowanie wersji...");
            ensure_installed(&downloader, &game_dir, &json, &rep).await?;

            let uuid = offline_uuid(&username);
            let options = LaunchOptions {
                username,
                uuid,
                token: "0".to_string(),
                ram_gb,
                java_path,
                game_dir,
                launcher_name: "RustyLauncher".to_string(),
                launcher_version: "1.0.0".to_string(),
                server: None,
                port: None,
            };
            let command = build_command(&json, &options)?;

            let mut child = tokio::process::Command::new(&options.java_path)
                .args(&command[1..])
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .current_dir(&options.game_dir)
                .spawn()?;

            if let Some(stdout) = child.stdout.take() {
                let _rep2 = rep.clone();
                tokio::spawn(async move {
                    use tokio::io::AsyncBufReadExt;
                    let reader = tokio::io::BufReader::new(stdout);
                    let mut lines = reader.lines();
                    while let Ok(Some(_line)) = lines.next_line().await {
                    }
                });
            }

            let _status = child.wait().await?;
            Ok(())
        });

        self.task = Some(task);
    }
}

impl eframe::App for LauncherApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(task) = self.task.take() {
            if task.is_finished() {
                let _result = futures::executor::block_on(task);
                match _result {
                    Ok(Ok(())) => {
                        self.status = "Gra została zamknięta".to_string();
                        self.log("Gra zakończona".to_string());
                    }
                    Ok(Err(e)) => {
                        self.status = format!("Błąd: {e}");
                        self.log(format!("Błąd: {e}"));
                    }
                    Err(e) => {
                        self.status = format!("Błąd wątku: {e}");
                        self.log(format!("Błąd wątku: {e}"));
                    }
                }
                self.installing = false;
            } else {
                self.task = Some(task);
            }
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Rusty Launcher");
            ui.separator();

            ui.horizontal(|ui| {
                ui.label("Nick gracza:");
                ui.text_edit_singleline(&mut self.config.username);
            });
            if self.config.username.is_empty()
                || self.config.username.contains(char::is_whitespace)
            {
                ui.colored_label(egui::Color32::RED, "Nieprawidłowy nick");
            }

            ui.separator();

            ui.horizontal(|ui| {
                ui.label("Loader:");
                egui::ComboBox::from_label("")
                    .selected_text(format!("{:?}", self.loader))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.loader, Loader::Vanilla, "Vanilla");
                        ui.selectable_value(&mut self.loader, Loader::Fabric, "Fabric");
                        ui.selectable_value(&mut self.loader, Loader::Forge, "Forge");
                    });
            });

            ui.horizontal(|ui| {
                ui.label("Wersja:");
                egui::ComboBox::from_label("")
                    .selected_text(&self.version_list[self.selected_version_idx])
                    .show_ui(ui, |ui| {
                        for (i, v) in self.version_list.iter().enumerate() {
                            ui.selectable_value(&mut self.selected_version_idx, i, v);
                        }
                    });
            });

            ui.checkbox(
                &mut self.show_only_installed,
                "Tylko zainstalowane lokalnie",
            );

            ui.separator();

            ui.horizontal(|ui| {
                ui.label("RAM (GB):");
                ui.add(egui::Slider::new(&mut self.ram_gb, 1..=12));
            });

            ui.horizontal(|ui| {
                ui.label("Java:");
                ui.text_edit_singleline(&mut self.java_path);
            });

            ui.separator();

            ui.horizontal(|ui| {
                let btn_label = if self.installing {
                    "Instalowanie..."
                } else {
                    "Graj"
                };
                if ui.add_enabled(!self.installing, egui::Button::new(btn_label)).clicked() {
                    self.start_install_and_launch(ctx.clone());
                }
                if ui.button("Otwórz folder gry").clicked() {
                    if let Err(e) = open::that(&self.game_dir) {
                        self.log(format!("Błąd otwierania folderu: {e}"));
                    }
                }
            });

            ui.separator();

            ui.label(&self.status);
            {
                let rep = self.progress.blocking_lock();
                let (current, max) = rep.get_progress();
                if max > 0 {
                    let progress = current as f32 / max as f32;
                    ui.add(
                        egui::ProgressBar::new(progress).text(format!(
                            "{current}/{max}"
                        )),
                    );
                }
            }

            ui.separator();

            ui.label("Logi:");
            egui::ScrollArea::vertical()
                .max_height(200.0)
                .show(ui, |ui| {
                    for log_entry in &self.logs {
                        ui.label(log_entry);
                    }
                });
        });

        self.config.loader = format!("{:?}", self.loader);
        self.config.version = self.version_list[self.selected_version_idx].clone();
        self.config.ram_gb = self.ram_gb;
        self.config.only_installed = self.show_only_installed;
        self.save_config();

        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}