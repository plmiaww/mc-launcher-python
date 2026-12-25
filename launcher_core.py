import os
import sys
import json
import uuid
import hashlib
import shutil
import subprocess
from pathlib import Path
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
