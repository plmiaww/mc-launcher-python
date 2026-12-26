import sys
import threading
import time
import customtkinter as ctk
import launcher_core as core

ctk.set_appearance_mode("Dark")
ctk.set_default_color_theme("blue")

class MinecraftLauncherApp(ctk.CTk):
    def __init__(self):
        super().__init__()

        self.title("Rusty Launcher — Nowoczesny Launcher Minecraft")
        self.geometry("960x640")
        self.minsize(850, 520)

        self.config_data = core.load_config()
        self.is_running = False
        self.install_in_progress = False

        self._init_ui()
        self._load_initial_data()

    def _init_ui(self):
        self.grid_columnconfigure(1, weight=1)
        self.grid_rowconfigure(0, weight=1)

        # Sidebar
        self.sidebar_frame = ctk.CTkFrame(self, width=280, corner_radius=0)
        self.sidebar_frame.grid(row=0, column=0, sticky="nsew")
        self.sidebar_frame.grid_rowconfigure(11, weight=1)

        self.logo_label = ctk.CTkLabel(
            self.sidebar_frame, text="⚡ RustyLauncher", font=ctk.CTkFont(size=22, weight="bold")
        )
        self.logo_label.grid(row=0, column=0, padx=20, pady=(25, 15), sticky="w")

        self.nick_label = ctk.CTkLabel(self.sidebar_frame, text="Nazwa gracza (Offline):", font=ctk.CTkFont(size=12, weight="bold"))
        self.nick_label.grid(row=1, column=0, padx=20, pady=(10, 2), sticky="w")
        
        self.nick_entry = ctk.CTkEntry(self.sidebar_frame, placeholder_text="Wpisz nick...")
        self.nick_entry.grid(row=2, column=0, padx=20, pady=(0, 10), sticky="ew")
        self.nick_entry.insert(0, self.config_data.get("username", "Player"))

        self.loader_label = ctk.CTkLabel(self.sidebar_frame, text="Typ modloaderu:", font=ctk.CTkFont(size=12, weight="bold"))
        self.loader_label.grid(row=3, column=0, padx=20, pady=(5, 2), sticky="w")

        self.loader_menu = ctk.CTkOptionMenu(
            self.sidebar_frame, values=["Vanilla", "Fabric", "Forge"], command=self._on_loader_changed
        )
        self.loader_menu.grid(row=4, column=0, padx=20, pady=(0, 10), sticky="ew")
        self.loader_menu.set(self.config_data.get("loader", "Vanilla"))

        self.version_label = ctk.CTkLabel(self.sidebar_frame, text="Wersja Minecrafta:", font=ctk.CTkFont(size=12, weight="bold"))
        self.version_label.grid(row=5, column=0, padx=20, pady=(5, 2), sticky="w")

        self.version_menu = ctk.CTkOptionMenu(self.sidebar_frame, values=core.POPULAR_VERSIONS)
        self.version_menu.grid(row=6, column=0, padx=20, pady=(0, 5), sticky="ew")
        self.version_menu.set(self.config_data.get("version", "1.21.4"))

        self.filter_var = ctk.BooleanVar(value=self.config_data.get("only_installed", False))
        self.filter_checkbox = ctk.CTkCheckBox(
            self.sidebar_frame, text="Tylko zainstalowane lokalnie", variable=self.filter_var, command=self._on_filter_toggle
        )
        self.filter_checkbox.grid(row=7, column=0, padx=20, pady=(0, 10), sticky="w")

        self.ram_label = ctk.CTkLabel(self.sidebar_frame, text=f"Przydział RAM: {self.config_data.get('ram_gb', 4)} GB", font=ctk.CTkFont(size=12, weight="bold"))
        self.ram_label.grid(row=8, column=0, padx=20, pady=(5, 0), sticky="w")

        self.ram_slider = ctk.CTkSlider(self.sidebar_frame, from_=1, to=16, number_of_steps=15, command=self._on_ram_slider)
        self.ram_slider.grid(row=9, column=0, padx=20, pady=(0, 10), sticky="ew")
        self.ram_slider.set(self.config_data.get("ram_gb", 4))

        # Mod downloads (Modrinth)
        self.mod_frame = ctk.CTkFrame(self.sidebar_frame, fg_color="transparent")
        self.mod_frame.grid(row=10, column=0, padx=20, pady=(0, 10), sticky="ew")
        self.mod_frame.grid_columnconfigure(0, weight=1)

        self.mods_btn = ctk.CTkButton(
            self.mod_frame, text="📦 Pobierz mod/texture pack (Modrinth)",
            fg_color="transparent", border_width=1, text_color=("gray10", "gray90"),
            command=self._on_mod_download_clicked
        )
        self.mods_btn.grid(row=0, column=0, sticky="ew")

        self.mods_label = ctk.CTkLabel(
            self.mod_frame,
            text="Zainstalowane dodatki: 0",
            font=ctk.CTkFont(size=11), text_color=("gray30", "gray70")
        )
        self.mods_label.grid(row=1, column=0, pady=(4, 0), sticky="w")

        self.folder_btn = ctk.CTkButton(
            self.sidebar_frame, text="📁 Otwórz folder gry", fg_color="transparent", border_width=1,
            text_color=("gray10", "gray90"), command=core.open_game_dir
        )
        self.folder_btn.grid(row=11, column=0, padx=20, pady=(5, 10), sticky="ew")

        self.play_btn = ctk.CTkButton(
            self.sidebar_frame, text="GRAJ", font=ctk.CTkFont(size=16, weight="bold"),
            fg_color="#2ecc71", hover_color="#27ae60", height=45, command=self._on_play_clicked
        )
        self.play_btn.grid(row=13, column=0, padx=20, pady=(10, 25), sticky="ew")

        # Main panel
        self.main_frame = ctk.CTkFrame(self, fg_color=("gray95", "gray15"), corner_radius=0)
        self.main_frame.grid(row=0, column=1, sticky="nsew")
        self.main_frame.grid_rowconfigure(2, weight=1)
        self.main_frame.grid_columnconfigure(0, weight=1)

        self.status_card = ctk.CTkFrame(self.main_frame, fg_color=("white", "gray20"), corner_radius=10)
        self.status_card.grid(row=0, column=0, padx=20, pady=(20, 10), sticky="ew")
        self.status_card.grid_columnconfigure(0, weight=1)

        self.status_label = ctk.CTkLabel(
            self.status_card, text="Gotowy do uruchomienia gry.", font=ctk.CTkFont(size=14, weight="bold"), anchor="w"
        )
        self.status_label.grid(row=0, column=0, padx=15, pady=(15, 5), sticky="w")

        self.progress_bar = ctk.CTkProgressBar(self.status_card)
        self.progress_bar.grid(row=1, column=0, padx=15, pady=(5, 15), sticky="ew")
        self.progress_bar.set(0)

        self.logs_header_frame = ctk.CTkFrame(self.main_frame, fg_color="transparent")
        self.logs_header_frame.grid(row=1, column=0, padx=20, pady=(10, 0), sticky="ew")
        self.logs_header_frame.grid_columnconfigure(0, weight=1)

        self.logs_title = ctk.CTkLabel(
            self.logs_header_frame, text="Konsola logów", font=ctk.CTkFont(size=13, weight="bold")
        )
        self.logs_title.grid(row=0, column=0, sticky="w")

        self.clear_logs_btn = ctk.CTkButton(
            self.logs_header_frame, text="Wyczyść logi", width=90, height=24, font=ctk.CTkFont(size=11),
            fg_color="transparent", border_width=1, command=self._clear_logs
        )
        self.clear_logs_btn.grid(row=0, column=1, sticky="e")

        self.log_textbox = ctk.CTkTextbox(
            self.main_frame, font=ctk.CTkFont(family="Consolas", size=12), corner_radius=10
        )
        self.log_textbox.grid(row=2, column=0, padx=20, pady=(5, 20), sticky="nsew")
        self.log_textbox.configure(state="disabled")

        self.log("[INFO] Rusty Launcher został pomyślnie uruchomiony.")
        self.log(f"[INFO] Katalog gry: {core.GAME_DIR}")
        self._refresh_addons_label()

    def log(self, message: str):
        def _append():
            self.log_textbox.configure(state="normal")
            self.log_textbox.insert("end", message + "\n")
            self.log_textbox.see("end")
            self.log_textbox.configure(state="disabled")
        self.after(0, _append)

    def _clear_logs(self):
        self.log_textbox.configure(state="normal")
        self.log_textbox.delete("1.0", "end")
        self.log_textbox.configure(state="disabled")

    def _on_ram_slider(self, value):
        ram = int(value)
        self.ram_label.configure(text=f"Przydział RAM: {ram} GB")
        self.config_data["ram_gb"] = ram

    def _on_filter_toggle(self):
        self.config_data["only_installed"] = self.filter_var.get()
        self._update_version_list()

    def _on_loader_changed(self, loader: str):
        self.config_data["loader"] = loader
        self._update_version_list()

    def _load_initial_data(self):
        self._update_version_list()

    def _update_version_list(self):
        only_installed = self.filter_var.get()
        loader = self.loader_menu.get()

        if only_installed:
            installed = core.get_installed_versions_list()
            if loader.lower() == "fabric":
                versions = [v for v in installed if "fabric" in v.lower()]
            elif loader.lower() == "forge":
                versions = [v for v in installed if "forge" in v.lower()]
            else:
                versions = [v for v in installed if "fabric" not in v.lower() and "forge" not in v.lower()]
            if not versions:
                versions = ["Brak zainstalowanych"]
        else:
            if loader.lower() == "fabric":
                try:
                    ml = core.mll.mod_loader.get_mod_loader("fabric")
                    versions = ml.get_minecraft_versions(True)
                except Exception:
                    versions = core.POPULAR_VERSIONS
            elif loader.lower() == "forge":
                try:
                    ml = core.mll.mod_loader.get_mod_loader("forge")
                    versions = ml.get_minecraft_versions(True)
                except Exception:
                    versions = core.POPULAR_VERSIONS
            else:
                versions = core.POPULAR_VERSIONS

        self.version_menu.configure(values=versions)
        current_v = self.config_data.get("version", versions[0])
        if current_v in versions:
            self.version_menu.set(current_v)
        else:
            self.version_menu.set(versions[0])

    def _on_play_clicked(self):
        if self.is_running or self.install_in_progress:
            return

        username = self.nick_entry.get().strip()
        valid, err_msg = core.validate_username(username)
        if not valid:
            self.log(f"[ERROR] Błąd walidacji nicku: {err_msg}")
            self.status_label.configure(text=f"Błąd: {err_msg}")
            return

        self.config_data["username"] = username
        self.config_data["version"] = self.version_menu.get()
        self.config_data["loader"] = self.loader_menu.get()
        core.save_config(self.config_data)

        version_id = self.version_menu.get()
        if version_id == "Brak zainstalowanych":
            self.log("[ERROR] Nie wybrano prawidłowej wersji gry.")
            return

        loader = self.loader_menu.get()
        ram = int(self.ram_slider.get())

        threading.Thread(
            target=self._install_and_launch_thread,
            args=(version_id, loader, username, ram),
            daemon=True
        ).start()

    def _install_and_launch_thread(self, version_id: str, loader: str, username: str, ram: int):
        self.install_in_progress = True
        self._set_controls_state("disabled")

        try:
            target_version_id = version_id
            if loader.lower() in ["fabric", "forge"]:
                ml = core.mll.mod_loader.get_mod_loader(loader.lower())
                latest_loader = ml.get_latest_loader_version(version_id)
                target_version_id = ml.get_installed_version(version_id, latest_loader)

            if not core.is_version_installed(target_version_id):
                self.log(f"[INFO] Wersja {target_version_id} nie jest zainstalowana. Rozpoczynam pobieranie i instalację...")
                
                callbacks = {
                    "setStatus": lambda status: self.after(0, lambda: self.status_label.configure(text=status)),
                    "setProgress": lambda progress: self.after(0, lambda: self._safe_set_progress(progress)),
                    "setMax": lambda maximum: self.after(0, lambda: self._safe_set_max(maximum))
                }
                
                core.install_game_version(version_id, loader, None, callbacks)
                self.log(f"[INFO] Instalacja {target_version_id} zakończona pomyślnie.")
            else:
                self.log(f"[INFO] Wersja {target_version_id} jest już zainstalowana.")
                self.after(0, lambda: self.status_label.configure(text="Uruchamianie gry..."))

            self.after(0, lambda: self.progress_bar.set(1.0))

            self.is_running = True
            process = core.launch_game(target_version_id, username, ram, self.log)
            
            self.after(0, lambda: self.status_label.configure(text="Gra uruchomiona i działa."))
            
            if process.stdout:
                for line in process.stdout:
                    clean_line = line.rstrip()
                    if clean_line:
                        self.log(f"[MC] {clean_line}")
            
            process.wait()
            self.log(f"[INFO] Proces gry zakończył się z kodem: {process.returncode}")

        except Exception as e:
            self.log(f"[ERROR] Wystąpił błąd: {e}")
            self.after(0, lambda: self.status_label.configure(text="Wystąpił błąd podczas uruchamiania."))
        
        finally:
            self.install_in_progress = False
            self.is_running = False
            self.after(0, lambda: self._set_controls_state("normal"))
            self.after(0, lambda: self.status_label.configure(text="Gotowy do uruchomienia gry."))
            self._update_version_list()

    def _safe_set_max(self, maximum: int):
        self.max_progress = max(maximum, 1)

    def _safe_set_progress(self, progress: int):
        if hasattr(self, 'max_progress') and self.max_progress > 0:
            val = min(max(progress / self.max_progress, 0.0), 1.0)
            self.progress_bar.set(val)

    def _set_controls_state(self, state: str):
        for w in (self.play_btn, self.nick_entry, self.loader_menu,
                  self.version_menu, self.filter_checkbox, self.ram_slider,
                  self.mods_btn, self.folder_btn):
            w.configure(state=state)

    def _refresh_addons_label(self):
        def _update():
            count = core.get_installed_addons_count()
            self.mods_label.configure(text=f"Zainstalowane dodatki: {count}")
        self.after(0, _update)

    def _on_mod_download_clicked(self):
        if self.install_in_progress or self.is_running:
            return
        version_id = self.version_menu.get()
        if version_id == "Brak zainstalowanych":
            self.log("[ERROR] Wybierz wersję gry przed pobieraniem modów.")
            return
        ModBrowserWindow(self, version_id, self.loader_menu.get())

    def on_closing(self):
        core.save_config(self.config_data)
        self.destroy()


class ModBrowserWindow(ctk.CTkToplevel):
    def __init__(self, parent_app: "MinecraftLauncherApp", version_id: str, loader: str):
        super().__init__(parent_app)
        self.app = parent_app
        self.version_id = version_id
        self.loader = loader
        self.results: list[dict] = []
        self.search_in_progress = False

        self.title(f"Przeglądarka modów — {version_id}")
        self.geometry("620x560")
        self.minsize(520, 420)
        self.transient(parent_app)
        self.grid_columnconfigure(0, weight=1)
        self.grid_rowconfigure(2, weight=1)

        self.search_frame = ctk.CTkFrame(self, fg_color="transparent")
        self.search_frame.grid(row=0, column=0, padx=15, pady=(15, 5), sticky="ew")
        self.search_frame.grid_columnconfigure(0, weight=1)

        self.search_entry = ctk.CTkEntry(
            self.search_frame, placeholder_text="Szukaj modów na Modrinth (np. sodium, JEI, optifine)..."
        )
        self.search_entry.grid(row=0, column=0, sticky="ew", padx=(0, 8))
        self.search_entry.bind("<Return>", lambda e: self._do_search())

        self.search_btn = ctk.CTkButton(self.search_frame, text="Szukaj", width=90, command=self._do_search)
        self.search_btn.grid(row=0, column=1)

        self.info_label = ctk.CTkLabel(
            self, text=f"Wersja: {version_id} | Loader: {loader}. Wyniki filtrowane wg wersji i loadera.",
            font=ctk.CTkFont(size=11), text_color=("gray30", "gray70")
        )
        self.info_label.grid(row=1, column=0, padx=15, sticky="w")

        self.results_frame = ctk.CTkScrollableFrame(self, label_text="Wyniki")
        self.results_frame.grid(row=2, column=0, padx=15, pady=5, sticky="nsew")
        self.results_frame.grid_columnconfigure(0, weight=1)

        self.status_label = ctk.CTkLabel(self, text="Wpisz frazę i kliknij Szukaj.", font=ctk.CTkFont(size=11))
        self.status_label.grid(row=3, column=0, padx=15, pady=(0, 10), sticky="w")

        self.search_entry.focus_set()

    def _do_search(self):
        if self.search_in_progress:
            return
        query = self.search_entry.get().strip()
        if not query:
            self.status_label.configure(text="Wpisz frazę wyszukiwania.")
            return

        self.search_in_progress = True
        self.search_btn.configure(state="disabled")
        self.status_label.configure(text="Wyszukiwanie...")
        for w in self.results_frame.winfo_children():
            w.destroy()
        self.results = []

        threading.Thread(target=self._search_thread, args=(query,), daemon=True).start()

    def _search_thread(self, query: str):
        results = core.search_modrinth(query, self.version_id, self.loader)
        self.after(0, lambda: self._render_results(results))

    def _render_results(self, results: list[dict]):
        self.search_in_progress = False
        self.search_btn.configure(state="normal")
        self.results = results

        for w in self.results_frame.winfo_children():
            w.destroy()

        if not results:
            self.status_label.configure(text="Brak wyników dla wybranej wersji/loadera.")
            return

        self.status_label.configure(text=f"Znaleziono {len(results)} wyników. Kliknij 'Pobierz'.")
        for idx, item in enumerate(results):
            row = ctk.CTkFrame(self.results_frame, fg_color=("gray85", "gray25"), corner_radius=8)
            row.grid(row=idx, column=0, padx=4, pady=4, sticky="ew")
            row.grid_columnconfigure(0, weight=1)

            title = ctk.CTkLabel(row, text=item["title"], font=ctk.CTkFont(size=13, weight="bold"), anchor="w")
            title.grid(row=0, column=0, padx=10, pady=(8, 0), sticky="w")

            desc = item["description"] or ""
            if len(desc) > 90:
                desc = desc[:90] + "..."
            desc_label = ctk.CTkLabel(row, text=desc, font=ctk.CTkFont(size=11), anchor="w",
                                      text_color=("gray25", "gray75"))
            desc_label.grid(row=1, column=0, padx=10, pady=(0, 8), sticky="w")

            btn = ctk.CTkButton(row, text="Pobierz", width=80,
                                command=lambda i=item: self._download_mod(i))
            btn.grid(row=0, column=1, rowspan=2, padx=10, pady=8)

    def _download_mod(self, item: dict):
        threading.Thread(target=self._download_thread, args=(item,), daemon=True).start()

    def _download_thread(self, item: dict):
        slug = item["slug"]
        self.after(0, lambda: self.status_label.configure(text=f"Pobieranie plików dla: {item['title']}..."))

        files = core.get_modrinth_files(slug, self.version_id, self.loader)
        if not files:
            # Fallback: any file regardless of version filter
            files = core.get_modrinth_files(slug)

        if not files:
            self.after(0, lambda: self.status_label.configure(text="Nie znaleziono plików do pobrania."))
            return

        file_info = files[0]
        tmp_dir = core.GAME_DIR / "downloads"
        saved_path = core.download_modrinth_file(file_info["url"], tmp_dir, self.app.log)
        if not saved_path:
            return

        installed = core.install_mod_for_version(self.version_id, saved_path, self.app.log)
        if installed:
            self.after(0, lambda: self.status_label.configure(text=f"Zainstalowano: {item['title']}"))
            self.app.log(f"[MOD] Dodatek '{item['title']}' został zainstalowany dla {self.version_id}.")
            self.app._refresh_addons_label()


if __name__ == "__main__":
    app = MinecraftLauncherApp()
    app.protocol("WM_DELETE_WINDOW", app.on_closing)
    app.mainloop()
