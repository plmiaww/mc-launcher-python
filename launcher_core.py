import os
import re
import sys
import json
import uuid
import hashlib
import shutil
import zipfile
import subprocess
import tempfile
from pathlib import Path
import requests
import minecraft_launcher_lib as mll

BASE_DIR = Path(__file__).resolve().parent
GAME_DIR = BASE_DIR / "minecraft_data"
CONFIG_PATH = BASE_DIR / "config.json"

POPULAR_VERSIONS = [
    "1.21.4",
    "1.20.4",
    "1.19.4",
    "1.18.2",
    "1.16.5",
    "1.12.2",
    "1.8.9"
]

DEFAULT_CONFIG = {
    "username": "Player",
    "ram_gb": 4,
    "loader": "Vanilla",
    "version": "1.21.4",
    "only_installed": False
}

def load_config() -> dict:
    try:
        if CONFIG_PATH.is_file():
            with open(CONFIG_PATH, "r", encoding="utf-8") as f:
                data = json.load(f)
                config = DEFAULT_CONFIG.copy()
                config.update(data)
                return config
    except Exception:
        pass
    return DEFAULT_CONFIG.copy()

def save_config(config: dict):
    try:
        with open(CONFIG_PATH, "w", encoding="utf-8") as f:
            json.dump(config, f, ensure_ascii=False, indent=4)
    except Exception as e:
        print(f"Error saving config: {e}")

def validate_username(username: str) -> tuple[bool, str]:
    if not username:
        return False, "Nazwa gracza nie może być pusta."
    if any(c.isspace() for c in username):
        return False, "Nazwa gracza nie może zawierać spacji."
    if not all(c.isalnum() or c == '_' for c in username):
        return False, "Nazwa gracza może zawierać tylko litery, cyfry i podkreślenia (_)."
    if len(username) < 3 or len(username) > 16:
        return False, "Nazwa gracza musi mieć od 3 do 16 znaków."
    return True, ""

def generate_offline_uuid(username: str) -> str:
    hasher = hashlib.md5(f"OfflinePlayer:{username}".encode("utf-8"))
    digest = hasher.digest()
    bytes_list = bytearray(digest)
    bytes_list[6] = (bytes_list[6] & 0x0F) | 0x30
    bytes_list[8] = (bytes_list[8] & 0x3F) | 0x80
    return str(uuid.UUID(bytes=bytes(bytes_list)))

def get_installed_versions_list() -> list[str]:
    try:
        if not GAME_DIR.exists():
            return []
        versions = mll.utils.get_installed_versions(GAME_DIR)
        return [v["id"] for v in versions]
    except Exception:
        return []

def is_version_installed(version_id: str) -> bool:
    try:
        if not GAME_DIR.exists():
            return False
        return mll.utils.is_version_valid(version_id, GAME_DIR)
    except Exception:
        return False


def find_java_executable(java_path_str: str | None = None) -> str:
    if java_path_str and os.path.isfile(java_path_str):
        return java_path_str
    
    try:
        sys_javas = mll.java_utils.find_system_java_versions_information()
        for j in sys_javas:
            jp = j.get("java_path")
            if jp and os.path.isfile(jp):
                if jp.endswith("javaw.exe"):
                    java_alt = jp.replace("javaw.exe", "java.exe")
                    if os.path.isfile(java_alt):
                        return java_alt
                return jp
    except Exception:
        pass
    
    return "java"

def get_java_for_version(minecraft_version: str, callback=None) -> str:
    GAME_DIR.mkdir(parents=True, exist_ok=True)
    
    try:
        rt_info = mll.runtime.get_version_runtime_information(minecraft_version, GAME_DIR)
        if rt_info and "name" in rt_info:
            jvm_name = rt_info["name"]
            exec_path = mll.runtime.get_executable_path(jvm_name, GAME_DIR)
            if not exec_path or not os.path.isfile(exec_path):
                if callback:
                    callback.get("setStatus", lambda s: None)(f"Pobieranie środowiska Java ({jvm_name})...")
                mll.runtime.install_jvm_runtime(jvm_name, GAME_DIR, callback=callback)
                exec_path = mll.runtime.get_executable_path(jvm_name, GAME_DIR)
            
            if exec_path and os.path.isfile(exec_path):
                if exec_path.endswith("javaw.exe"):
                    alt = exec_path.replace("javaw.exe", "java.exe")
                    if os.path.isfile(alt):
                        exec_path = alt
                return exec_path
    except Exception as e:
        print(f"Runtime automatic resolution info failed: {e}")
        
    try:
        installed_runtimes = mll.runtime.get_installed_jvm_runtimes(GAME_DIR)
        for rt in installed_runtimes:
            ep = mll.runtime.get_executable_path(rt, GAME_DIR)
            if ep and os.path.isfile(ep):
                if ep.endswith("javaw.exe"):
                    alt = ep.replace("javaw.exe", "java.exe")
                    if os.path.isfile(alt):
                        ep = alt
                return ep
    except Exception:
        pass

    return find_java_executable()

def install_game_version(version_id: str, loader: str, loader_version: str | None, callback: dict) -> str:
    GAME_DIR.mkdir(parents=True, exist_ok=True)
    loader_lower = loader.lower()
    
    if loader_lower in ["fabric", "forge"]:
        ml = mll.mod_loader.get_mod_loader(loader_lower)
        if not loader_version:
            loader_version = ml.get_latest_loader_version(version_id)
        
        java_exe = get_java_for_version(version_id, callback)
        
        installed_id = ml.install(
            minecraft_version=version_id,
            minecraft_directory=GAME_DIR,
            loader_version=loader_version,
            callback=callback,
            java=java_exe
        )
        return installed_id
    else:
        if not is_version_installed(version_id):
            mll.install.install_minecraft_version(version_id, GAME_DIR, callback=callback)
        return version_id

def launch_game(version_id: str, username: str, ram_gb: int, log_callback) -> subprocess.Popen:
    GAME_DIR.mkdir(parents=True, exist_ok=True)
    
    if not validate_username(username)[0]:
        raise ValueError("Nieprawidłowa nazwa gracza.")
    
    uuid_str = generate_offline_uuid(username)
    java_exe = get_java_for_version(version_id)
    
    options = mll.utils.generate_test_options()
    options["username"] = username
    options["uuid"] = uuid_str
    options["token"] = "0"
    options["executablePath"] = java_exe
    options["defaultExecutablePath"] = java_exe
    options["jvmArguments"] = [f"-Xmx{ram_gb}G", "-Xms1G"]
    options["launcherName"] = "RustyLauncher"
    options["launcherVersion"] = "1.0.0"
    options["gameDirectory"] = str(GAME_DIR)
    
    command = mll.command.get_minecraft_command(version_id, GAME_DIR, options)
    
    log_callback(f"[INFO] Uruchamianie wersji: {version_id}")
    log_callback(f"[INFO] Używana Java: {java_exe}")
    log_callback(f"[INFO] Katalog gry: {GAME_DIR}")
    log_callback(f"[INFO] Komenda: {' '.join(command)}")
    
    creationflags = 0
    if os.name == "nt":
        creationflags = subprocess.CREATE_NO_WINDOW
        
    process = subprocess.Popen(
        command,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        stdin=subprocess.DEVNULL,
        text=True,
        encoding="utf-8",
        errors="replace",
        cwd=str(GAME_DIR),
        creationflags=creationflags
    )
    return process

def open_game_dir():
    GAME_DIR.mkdir(parents=True, exist_ok=True)
    if os.name == "nt":
        os.startfile(GAME_DIR)
    elif sys.platform == "darwin":
        subprocess.run(["open", str(GAME_DIR)])
    else:
        subprocess.run(["xdg-open", str(GAME_DIR)])

# ---------------------------------------------------------------------------
# Modrinth mod/addon integration
# ---------------------------------------------------------------------------
MODRINTH_API = "https://api.modrinth.com/v2"

def search_modrinth(query: str, game_version: str | None = None,
                   loader: str | None = None) -> list[dict]:
    """
    Search Modrinth for mods/addons matching the query.
    Returns a list of dicts: {slug, title, description, icon_url, project_id}
    """
    facets = []
    if game_version:
        facets.append(f'["versions:{game_version}"]')
    if loader and loader.lower() in ("fabric", "forge", "quilt"):
        facets.append(f'["categories:{loader.lower()}"]')

    params = {"query": query, "limit": 20}
    if facets:
        params["facets"] = "[" + ",".join(facets) + "]"

    try:
        resp = requests.get(f"{MODRINTH_API}/search", params=params, timeout=10)
        resp.raise_for_status()
        hits = resp.json().get("hits", [])
        results = []
        for h in hits:
            results.append({
                "slug": h["slug"],
                "title": h["title"],
                "description": h.get("description", ""),
                "icon_url": h.get("icon_url"),
                "project_id": h["project_id"],
            })
        return results
    except Exception:
        return []

def get_modrinth_files(project_slug: str, game_version: str | None = None,
                       loader: str | None = None) -> list[dict]:
    """
    Get downloadable files for a Modrinth project.
    Returns list of {name, url, file_size} for the best-matching game version.
    """
    try:
        resp = requests.get(
            f"{MODRINTH_API}/project/{project_slug}/version",
            params={"game_versions": f'["{game_version}"]' if game_version else "",
                    "loaders": f'["{loader.lower()}"]' if loader and loader.lower() != "vanilla" else ""},
            timeout=10
        )
        resp.raise_for_status()
        versions = resp.json()
        files = []
        for v in versions:
            for f in v.get("files", []):
                if f.get("primary"):
                    files.append({"name": f["filename"], "url": f["url"],
                                   "file_size": f.get("size", 0)})
        return files
    except Exception:
        return []

def download_modrinth_file(url: str, dest_dir: Path, log_callback=None) -> str | None:
    """
    Download a file from Modrinth to dest_dir. Returns the saved path or None.
    """
    dest_dir.mkdir(parents=True, exist_ok=True)
    filename = url.split("/")[-1].split("?")[0]
    dest_path = dest_dir / filename
    try:
        if log_callback:
            log_callback(f"[MOD] Pobieranie: {filename}")
        resp = requests.get(url, stream=True, timeout=30)
        resp.raise_for_status()
        with open(dest_path, "wb") as f:
            for chunk in resp.iter_content(chunk_size=8192):
                f.write(chunk)
        if log_callback:
            log_callback(f"[MOD] Zapisano: {dest_path}")
        return str(dest_path)
    except Exception as e:
        if log_callback:
            log_callback(f"[ERROR] Błąd pobierania: {e}")
        return None

def install_mod_for_version(version_id: str, mod_path: str,
                            log_callback=None) -> bool:
    """
    Copy a downloaded .jar/.zip mod into the correct mods folder for the
    given version (handles Fabric/Forge/Vanilla layout).
    """
    try:
        loader_lower = version_id.lower()
        if "fabric" in loader_lower:
            mods_dir = GAME_DIR / "mods"
        elif "forge" in loader_lower:
            mods_dir = GAME_DIR / "mods"
        else:
            mods_dir = GAME_DIR / "mods"
        mods_dir.mkdir(parents=True, exist_ok=True)
        dest = mods_dir / Path(mod_path).name
        shutil.copy2(mod_path, dest)
        if log_callback:
            log_callback(f"[MOD] Zainstalowano: {dest.name}")
        return True
    except Exception as e:
        if log_callback:
            log_callback(f"[ERROR] Błąd instalacji moda: {e}")
        return False

def get_installed_addons_count() -> int:
    """Return count of installed addon files in the mods folder."""
    try:
        mods_dir = GAME_DIR / "mods"
        if mods_dir.is_dir():
            return len(list(mods_dir.glob("*.jar")) + list(mods_dir.glob("*.zip")))
    except Exception:
        pass
    return 0

