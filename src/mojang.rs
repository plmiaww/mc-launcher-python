//! Mojang version manifest, client json handling and vanilla installation.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::Context;
use serde::Deserialize;
use serde_json::Value;
use tokio::sync::Semaphore;

use crate::download::Downloader;
use crate::error::{AppError, Result};
use crate::launcher::ProgressReporter;
use crate::util;

pub const VERSION_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
pub const LIBRARIES_URL: &str = "https://libraries.minecraft.net";
pub const ASSET_URL: &str = "https://resources.download.minecraft.net";

#[derive(Debug, Deserialize, Clone)]
pub struct ManifestVersion {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    #[serde(default)]
    pub release_time: String,
}

#[derive(Debug, Deserialize)]
struct Manifest {
    versions: Vec<ManifestVersion>,
}

pub async fn fetch_manifest(d: &Downloader) -> Result<Vec<ManifestVersion>> {
    let manifest: Manifest = d.get_json(VERSION_MANIFEST_URL).await?;
    let mut versions = manifest.versions;
    versions.reverse();
    Ok(versions)
}

pub fn version_json_path(game_dir: &Path, id: &str) -> PathBuf {
    game_dir.join("versions").join(id).join(format!("{id}.json"))
}

pub fn client_jar_path(game_dir: &Path, id: &str) -> PathBuf {
    game_dir.join("versions").join(id).join(format!("{id}.jar"))
}

pub fn natives_dir(game_dir: &Path, id: &str) -> PathBuf {
    game_dir.join("versions").join(id).join("natives")
}

pub fn is_version_installed(game_dir: &Path, id: &str) -> bool {
    version_json_path(game_dir, id).is_file() && client_jar_path(game_dir, id).is_file()
}
pub async fn ensure_version_json(
    d: &Downloader,
    game_dir: &Path,
    id: &str,
    rep: &ProgressReporter,
) -> Result<Value> {
    let path = version_json_path(game_dir, id);
    if let Ok(text) = tokio::fs::read_to_string(&path).await {
        if let Ok(value) = serde_json::from_str::<Value>(&text) {
            if value.get("id").and_then(Value::as_str).is_some() {
                return Ok(value);
            }
        }
    }
    let versions = fetch_manifest(d).await?;
    let entry = versions.iter().find(|v| v.id == id)
        .with_context(|| format!("wersja '{id}' nie istnieje w manifeście Mojang"))?;
    rep.status(&format!("Pobieranie JSON wersji {id}..."));
    let json: Value = d.get_json(&entry.url).await?;
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(&path, serde_json::to_string_pretty(&json)?).await?;
    Ok(json)
}
pub async fn load_client_json(
    d: &Downloader,
    game_dir: &Path,
    id: &str,
    rep: &ProgressReporter,
) -> Result<Value> {
    let json = ensure_version_json(d, game_dir, id, rep).await?;
    let Some(parent_id) = json.get("inheritsFrom").and_then(Value::as_str) else {
        return Ok(json);
    };
    let parent = ensure_version_json(d, game_dir, parent_id, rep).await?;
    Ok(merge_values(&json, &parent))
}

pub fn merge_values(child: &Value, parent: &Value) -> Value {
    let mut merged = parent.clone();
    let (Some(child_obj), Some(parent_obj)) = (child.as_object(), parent.as_object()) else {
        return merged;
    };
    if let (Some(child_libs), Some(parent_libs)) = (
        child_obj.get("libraries").and_then(Value::as_array),
        parent_obj.get("libraries").and_then(Value::as_array),
    ) {
        let mut seen: Vec<String> = child_libs
            .iter()
            .filter_map(|lib| lib.get("name").and_then(Value::as_str))
            .map(group_artifact)
            .collect();
        let mut libs = child_libs.clone();
        for lib in parent_libs {
            let key = lib
                .get("name")
                .and_then(Value::as_str)
                .map(group_artifact)
                .unwrap_or_default();
            if !seen.iter().any(|s| s == &key) {
                seen.push(key);
                libs.push(lib.clone());
            }
        }
        merged["libraries"] = Value::Array(libs);
    }
    for (key, value) in child_obj {
        if key == "libraries" {
            continue;
        }
        match (value, merged.get(key)) {
            (Value::Array(child_list), Some(Value::Array(parent_list))) => {
                let mut list = child_list.clone();
                list.extend(parent_list.iter().cloned());
                merged[key] = Value::Array(list);
            }
            (Value::Object(child_map), Some(Value::Object(parent_map))) => {
                let mut map = parent_map.clone();
                for (inner_key, inner_value) in child_map {
                    if let (Some(Value::Array(existing)), Value::Array(additional)) =
                        (map.get(inner_key), inner_value)
                    {
                        let mut list = existing.clone();
                        list.extend(additional.iter().cloned());
                        map[inner_key] = Value::Array(list);
                    } else {
                        map.insert(inner_key.clone(), inner_value.clone());
                    }
                }
                merged[key] = Value::Object(map);
            }
            _ => {
                merged[key] = value.clone();
            }
        }
    }
    merged
}

#[derive(Debug, Clone, Copy, Default)]
pub struct RuleOptions {
    pub demo: bool,
    pub custom_resolution: bool,
    pub quick_play: bool,
}

fn rule_applies(rule: &Value, opts: &RuleOptions) -> bool {
    let allow = rule.get("action").and_then(Value::as_str) == Some("allow");
    let fallback = !allow;

    if let Some(os) = rule.get("os") {
        if let Some(name) = os.get("name").and_then(Value::as_str) {
            if name != util::os_name() {
                return fallback;
            }
        }
        if let Some(arch) = os.get("arch").and_then(Value::as_str) {
            if arch == "x86" && util::is_64bit() {
                return fallback;
            }
            if arch == "x64" && !util::is_64bit() {
                return fallback;
            }
        }
        if let Some(version) = os.get("version").and_then(Value::as_str) {
            if !util::system_os_version().starts_with(version) {
                return fallback;
            }
        }
    }

    if let Some(map) = rule.get("features").and_then(Value::as_object) {
        for key in map.keys() {
            let satisfied = match key.as_str() {
                "has_custom_resolution" => opts.custom_resolution,
                "is_demo_user" => opts.demo,
                "has_quick_plays_support" | "is_quick_play_singleplayer"
                | "is_quick_play_multiplayer" | "is_quick_play_realms" => opts.quick_play,
                _ => true,
            };
            if !satisfied {
                return fallback;
            }
        }
    }
    !fallback
}

pub fn rules_pass(rules: Option<&Value>, opts: &RuleOptions) -> bool {
    let Some(list) = rules.and_then(Value::as_array) else {
        return true;
    };
    list.iter().all(|rule| rule_applies(rule, opts))
}

fn get_natives_classifier(lib: &Value) -> Option<String> {
    let value = lib.get("natives")?.get(util::os_name())?.as_str()?;
    Some(value.replace("${arch}", if util::is_64bit() { "64" } else { "32" }))
}

fn library_base_url(lib: &Value) -> String {
    lib.get("url")
        .and_then(Value::as_str)
        .map(|u| u.trim_end_matches('/').to_string())
        .unwrap_or_else(|| LIBRARIES_URL.to_string())
}

fn group_artifact(name: &str) -> String {
    name.split(':').take(2).collect::<Vec<_>>().join(":")
}
pub async fn ensure_installed(
    d: &Downloader,
    game_dir: &Path,
    json: &Value,
    rep: &ProgressReporter,
) -> Result<()> {
    ensure_client_jar(d, game_dir, json, rep).await?;
    install_libraries(d, game_dir, json, rep).await?;
    install_assets(d, game_dir, json, rep).await?;
    install_logging_config(d, game_dir, json, rep).await?;
    Ok(())
}

pub fn json_id(json: &Value) -> &str {
    json.get("id").and_then(Value::as_str).unwrap_or("unknown")
}

async fn ensure_client_jar(
    d: &Downloader,
    game_dir: &Path,
    json: &Value,
    rep: &ProgressReporter,
) -> Result<()> {
    let Some(download) = json.pointer("/downloads/client") else {
        return Ok(());
    };
    let Some(url) = download.get("url").and_then(Value::as_str) else {
        return Ok(());
    };
    rep.status(&format!("Pobieranie client.jar ({})...", json_id(json)));
    d.download_file(
        url,
        &client_jar_path(game_dir, json_id(json)),
        download.get("sha1").and_then(Value::as_str),
        download.get("size").and_then(Value::as_u64),
    )
    .await?;
    Ok(())
}
async fn install_libraries(
    d: &Downloader,
    game_dir: &Path,
    json: &Value,
    rep: &ProgressReporter,
) -> Result<()> {
    let opts = RuleOptions::default();
    let Some(libraries) = json.get("libraries").and_then(Value::as_array) else {
        return Ok(());
    };
    let active: Vec<Value> = libraries
        .iter()
        .filter(|lib| rules_pass(lib.get("rules"), &opts))
        .cloned()
        .collect();
    let total = active.len();
    rep.set_max(total);
    rep.status(&format!("Pobieranie bibliotek (0/{total})..."));

    let semaphore = Arc::new(Semaphore::new(8));
    let mut tasks = Vec::new();
    for library in active {
        let d = d.clone();
        let game_dir = game_dir.to_path_buf();
        let version_id = json_id(json).to_string();
        let rep = rep.clone();
        let semaphore = Arc::clone(&semaphore);
        tasks.push(tokio::spawn(async move {
            let _permit = semaphore
                .acquire_owned()
                .await
                .map_err(|e| AppError::Other(e.to_string()))?;
            install_one_library(&d, &game_dir, &version_id, &library, &rep).await
        }));
    }
    for task in tasks {
        task.await
            .map_err(|e| AppError::Other(e.to_string()))??;
        rep.file_done();
    }
    Ok(())
}

async fn install_one_library(
    d: &Downloader,
    game_dir: &Path,
    version_id: &str,
    library: &Value,
    rep: &ProgressReporter,
) -> Result<()> {
    let Some(name) = library.get("name").and_then(Value::as_str) else {
        return Ok(());
    };
    let libraries_dir = game_dir.join("libraries");

    let (url, relative, sha1, size) =
        if let Some(artifact) = library.pointer("/downloads/artifact") {
            (
                artifact.get("url").and_then(Value::as_str).unwrap_or_default().to_string(),
                artifact
                    .get("path")
                    .and_then(Value::as_str)
                    .map(PathBuf::from)
                    .unwrap_or(util::maven_relative_path(name)?),
                artifact.get("sha1").and_then(Value::as_str).map(str::to_string),
                artifact.get("size").and_then(Value::as_u64),
            )
        } else {
            let base = library_base_url(library);
            let relative = util::maven_relative_path(name)?;
            let url = format!("{}/{}", base, relative.to_string_lossy().replace('\\', "/"));
            (
                url,
                relative,
                library.get("sha1").and_then(Value::as_str).map(str::to_string),
                None,
            )
        };
    if !url.is_empty() {
        rep.status(&format!("Biblioteka {name}..."));
        d.download_file(&url, &libraries_dir.join(&relative), sha1.as_deref(), size)
            .await?;
    }

    if let Some(classifier) = get_natives_classifier(library) {
        let native_relative = util::maven_relative_path(&format!("{name}:{classifier}"))?;
        let (native_url, native_sha1) = if let Some(classifiers) =
            library.pointer("/downloads/classifiers").and_then(Value::as_object)
        {
            let entry = classifiers.get(&classifier);
            (
                entry.and_then(|e| e.get("url")).and_then(Value::as_str).map(str::to_string),
                entry.and_then(|e| e.get("sha1")).and_then(Value::as_str).map(str::to_string),
            )
        } else {
            (None, None)
        };
        let native_url = native_url.unwrap_or_else(|| {
            format!("{}/{}", library_base_url(library), native_relative.to_string_lossy().replace('\\', "/"))
        });
        let native_dest = libraries_dir.join(&native_relative);
        d.download_file(&native_url, &native_dest, native_sha1.as_deref(), None)
            .await?;
        rep.status(&format!("Wypakowywanie natives ({name})..."));
        extract_natives_zip(&native_dest, &natives_dir(game_dir, version_id), library)?;
    }
    Ok(())
}

fn extract_natives_zip(zip_path: &Path, dest: &Path, library: &Value) -> Result<()> {
    std::fs::create_dir_all(dest)?;
    let file = std::fs::File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|e| AppError::Other(e.to_string()))?;
    let exclude: Vec<String> = library
        .pointer("/extract/exclude")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|e| AppError::Other(e.to_string()))?;
        let Some(relative) = entry.enclosed_name() else {
            continue;
        };
        let name = relative.to_string_lossy().replace('\\', "/");
        if exclude.iter().any(|prefix| name.starts_with(prefix.as_str())) {
            continue;
        }
        let target = dest.join(relative);
        if entry.is_dir() {
            std::fs::create_dir_all(target)?;
        } else {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut output = std::fs::File::create(target)?;
            std::io::copy(&mut entry, &mut output)?;
        }
    }
    Ok(())
}
async fn install_assets(
    d: &Downloader,
    game_dir: &Path,
    json: &Value,
    rep: &ProgressReporter,
) -> Result<()> {
    let Some(index) = json.pointer("/assetIndex") else {
        return Ok(());
    };
    let Some(index_url) = index.get("url").and_then(Value::as_str) else {
        return Ok(());
    };
    let index_name = json
        .get("assets")
        .and_then(Value::as_str)
        .or_else(|| index.get("id").and_then(Value::as_str))
        .context("client json nie zawiera assetIndex/assets")?;
    let index_path = game_dir
        .join("assets")
        .join("indexes")
        .join(format!("{index_name}.json"));
    rep.status("Pobieranie asset index...");
    d.download_file(
        index_url,
        &index_path,
        index.get("sha1").and_then(Value::as_str),
        index.get("size").and_then(Value::as_u64),
    )
    .await?;
    let index_json: Value = serde_json::from_slice(&tokio::fs::read(&index_path).await?)?;

    let mut hashes: Vec<(String, Option<u64>)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    if let Some(objects) = index_json.get("objects").and_then(Value::as_object) {
        for object in objects.values() {
            if let Some(hash) = object.get("hash").and_then(Value::as_str) {
                if seen.insert(hash.to_string()) {
                    hashes.push((hash.to_string(), object.get("size").and_then(Value::as_u64)));
                }
            }
        }
    }
    let total = hashes.len();
    rep.set_max(total);
    rep.status(&format!("Pobieranie assetów (0/{total})..."));

    let semaphore = Arc::new(Semaphore::new(16));
    let mut tasks = Vec::new();
    for (hash, size) in hashes {
        let d = d.clone();
        let game_dir = game_dir.to_path_buf();
        let _rep = rep.clone();
        let semaphore = Arc::clone(&semaphore);
        tasks.push(tokio::spawn(async move {
            let _permit = semaphore
                .acquire_owned()
                .await
                .map_err(|e| AppError::Other(e.to_string()))?;
            let prefix = &hash[..2];
            let url = format!("{ASSET_URL}/{prefix}/{hash}");
            let dest = game_dir
                .join("assets")
                .join("objects")
                .join(prefix)
                .join(&hash);
            d.download_file(&url, &dest, Some(&hash), size).await
        }));
    }
    for task in tasks {
        task.await
            .map_err(|e| AppError::Other(e.to_string()))??;
        rep.file_done();
    }
    Ok(())
}

async fn install_logging_config(
    d: &Downloader,
    game_dir: &Path,
    json: &Value,
    rep: &ProgressReporter,
) -> Result<()> {
    let Some(file) = json.pointer("/logging/client/file") else {
        return Ok(());
    };
    let (Some(url), Some(id)) = (
        file.get("url").and_then(Value::as_str),
        file.get("id").and_then(Value::as_str),
    ) else {
        return Ok(());
    };
    rep.status("Pobieranie konfiguracji logowania...");
    d.download_file(
        url,
        &game_dir.join("assets").join("log_configs").join(id),
        file.get("sha1").and_then(Value::as_str),
        file.get("size").and_then(Value::as_u64),
    )
    .await?;
    Ok(())
}
/// Options describing the running game (offline account).
#[derive(Debug, Clone)]
pub struct LaunchOptions {
    pub username: String,
    pub uuid: String,
    pub token: String,
    pub ram_gb: u32,
    pub java_path: String,
    pub game_dir: PathBuf,
    pub launcher_name: String,
    pub launcher_version: String,
    pub server: Option<String>,
    pub port: Option<String>,
}

impl LaunchOptions {
    pub fn jvm_arguments(&self) -> Vec<String> {
        vec![format!("-Xmx{}G", self.ram_gb), "-Xms1G".to_string()]
    }
}
/// Builds the `-cp` classpath: every allowed library (plus native jars) and
/// finally the version jar itself.
pub fn build_classpath(game_dir: &Path, json: &Value) -> Result<String> {
    let opts = RuleOptions::default();
    let libraries_dir = game_dir.join("libraries");
    let mut entries: Vec<String> = Vec::new();
    if let Some(libraries) = json.get("libraries").and_then(Value::as_array) {
        for library in libraries {
            if !rules_pass(library.get("rules"), &opts) {
                continue;
            }
            let Some(name) = library.get("name").and_then(Value::as_str) else {
                continue;
            };
            entries.push(
                libraries_dir
                    .join(util::maven_relative_path(name)?)
                    .to_string_lossy()
                    .into_owned(),
            );
            if let Some(classifier) = get_natives_classifier(library) {
                let native = util::maven_relative_path(&format!("{name}:{classifier}"))?;
                entries.push(libraries_dir.join(native).to_string_lossy().into_owned());
            }
        }
    }
    let jar_name = json.get("jar").and_then(Value::as_str).unwrap_or(json_id(json));
    entries.push(
        game_dir
            .join("versions")
            .join(jar_name)
            .join(format!("{jar_name}.jar"))
            .to_string_lossy()
            .into_owned(),
    );
    Ok(entries.join(util::classpath_separator()))
}
fn substitute(
    argument: &str,
    json: &Value,
    options: &LaunchOptions,
    classpath: &str,
    natives: &Path,
) -> String {
    let version_type = json.get("type").and_then(Value::as_str).unwrap_or("release");
    let assets_index = json
        .get("assets")
        .and_then(Value::as_str)
        .unwrap_or(json_id(json));
    argument
        .replace("${natives_directory}", &natives.to_string_lossy())
        .replace("${launcher_name}", &options.launcher_name)
        .replace("${launcher_version}", &options.launcher_version)
        .replace("${classpath}", classpath)
        .replace("${auth_player_name}", &options.username)
        .replace("${version_name}", json_id(json))
        .replace("${game_directory}", &options.game_dir.to_string_lossy())
        .replace(
            "${assets_root}",
            &options.game_dir.join("assets").to_string_lossy(),
        )
        .replace("${assets_index_name}", assets_index)
        .replace("${auth_uuid}", &options.uuid)
        .replace("${auth_access_token}", &options.token)
        .replace("${auth_session}", &options.token)
        .replace("${user_type}", "legacy")
        .replace("${version_type}", version_type)
        .replace("${user_properties}", "{}")
        .replace("${resolution_width}", "854")
        .replace("${resolution_height}", "480")
        .replace(
            "${game_assets}",
            &options.game_dir.join("assets/virtual/legacy").to_string_lossy(),
        )
        .replace(
            "${library_directory}",
            &options.game_dir.join("libraries").to_string_lossy(),
        )
        .replace("${classpath_separator}", util::classpath_separator())
}

fn eval_argument_list(
    list: &Value,
    json: &Value,
    options: &LaunchOptions,
    classpath: &str,
    natives: &Path,
    out: &mut Vec<String>,
) {
    let opts = RuleOptions::default();
    let Some(items) = list.as_array() else {
        return;
    };
    for item in items {
        if let Some(text) = item.as_str() {
            out.push(substitute(text, json, options, classpath, natives));
            continue;
        }
        let rules = item
            .get("rules")
            .or_else(|| item.get("compatibilityRules"));
        if !rules_pass(rules, &opts) {
            continue;
        }
        match item.get("value") {
            Some(Value::String(text)) => {
                out.push(substitute(text, json, options, classpath, natives));
            }
            Some(Value::Array(values)) => {
                for value in values {
                    if let Some(text) = value.as_str() {
                        out.push(substitute(text, json, options, classpath, natives));
                    }
                }
            }
            _ => {}
        }
    }
}
/// Builds the full launch command for the given (merged) client json.
pub fn build_command(json: &Value, options: &LaunchOptions) -> Result<Vec<String>> {
    let game_dir = &options.game_dir;
    let version_id = json_id(json);
    let natives = natives_dir(game_dir, version_id);
    std::fs::create_dir_all(&natives)?;
    let classpath = build_classpath(game_dir, json)?;

    let mut command = vec![options.java_path.clone()];
    command.extend(options.jvm_arguments());

    if let Some(arguments) = json.get("arguments").and_then(Value::as_object) {
        if let Some(jvm) = arguments.get("jvm") {
            eval_argument_list(jvm, json, options, &classpath, &natives, &mut command);
        } else {
            command.push(format!("-Djava.library.path={}", natives.to_string_lossy()));
            command.push("-cp".to_string());
            command.push(classpath.clone());
        }
    } else {
        command.push(format!("-Djava.library.path={}", natives.to_string_lossy()));
        command.push("-cp".to_string());
        command.push(classpath.clone());
    }

    let main_class = json
        .get("mainClass")
        .and_then(Value::as_str)
        .context("client json nie zawiera mainClass")?;
    command.push(main_class.to_string());

    if let Some(minecraft_arguments) = json.get("minecraftArguments").and_then(Value::as_str) {
        for token in minecraft_arguments.split_whitespace() {
            command.push(substitute(token, json, options, &classpath, &natives));
        }
    } else if let Some(arguments) = json.get("arguments").and_then(Value::as_object) {
        if let Some(game) = arguments.get("game") {
            eval_argument_list(game, json, options, &classpath, &natives, &mut command);
        }
    }

    if let Some(server) = &options.server {
        command.push("--server".to_string());
        command.push(server.clone());
        if let Some(port) = &options.port {
            command.push("--port".to_string());
            command.push(port.clone());
        }
    }
    Ok(command)
}