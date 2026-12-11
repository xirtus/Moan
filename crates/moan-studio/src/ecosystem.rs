//! 1-Click Ecosystem Installer for **PMS** (100 Physical Modeling Instruments) and
//! **VRIL** (3D Acoustic Stage, Neural Amp & Studio Rig) CLAP plug-ins inside Moan.
//!
//! Checks whether `PMS.clap` and `VRIL.clap` are already bundled next to Moan or
//! installed in the user's CLAP directory, and lets the user download + install the
//! latest GitHub release from `xirtus/pms` and `xirtus/Vril` in one click.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use egui::{Color32, RichText};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EcosystemPlugin {
    Pms,
    Vril,
}

impl EcosystemPlugin {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Pms => "PMS",
            Self::Vril => "VRIL",
        }
    }

    pub const fn repo(self) -> &'static str {
        match self {
            Self::Pms => "xirtus/pms",
            Self::Vril => "xirtus/Vril",
        }
    }

    pub const fn clap_filename(self) -> &'static str {
        match self {
            Self::Pms => "PMS.clap",
            Self::Vril => "VRIL.clap",
        }
    }

    pub const fn summary(self) -> &'static str {
        match self {
            Self::Pms => "100 Pure-Rust Physical Modeling Instruments (Strings, Piano, Winds, World)",
            Self::Vril => "3D Acoustic Stage, Neural Amp (.nam/.aidax), Cab IR & 365 Studio Rigs",
        }
    }
}

#[derive(Clone, Debug, Default)]
struct InstallerState {
    busy: bool,
    status: String,
    rescan_needed: bool,
}

fn state() -> &'static Mutex<InstallerState> {
    static STATE: OnceLock<Mutex<InstallerState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(InstallerState::default()))
}

/// User-writable CLAP plug-in install folder for this OS.
pub fn user_clap_dir() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Audio/Plug-Ins/CLAP"))
    } else if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA")
            .map(|d| PathBuf::from(d).join("Programs").join("Common").join("CLAP"))
    } else {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".clap"))
    }
}

/// Returns true if `plugin`'s `.clap` bundle/file is present in any Moan CLAP folder
/// (including bundled `<exe_dir>/clap/` or system CLAP paths).
pub fn is_installed(plugin: EcosystemPlugin) -> bool {
    let target = plugin.clap_filename();
    prowave_plugin_host::folders(prowave_plugin_host::Format::Clap)
        .into_iter()
        .any(|dir| dir.join(target).exists())
}

/// Returns true once after a background install finishes so the caller can trigger a CLAP rescan.
pub fn take_rescan_needed() -> bool {
    if let Ok(mut s) = state().lock() {
        let v = s.rescan_needed;
        s.rescan_needed = false;
        v
    } else {
        false
    }
}

/// Spawn a background download + extract of `plugin` from its latest GitHub release.
pub fn start_install(plugin: EcosystemPlugin) {
    {
        let Ok(mut s) = state().lock() else { return };
        if s.busy {
            return;
        }
        s.busy = true;
        s.status = format!("Checking latest {} release…", plugin.name());
    }
    std::thread::spawn(move || {
        let res = download_and_install(plugin);
        if let Ok(mut s) = state().lock() {
            s.busy = false;
            match res {
                Ok(dest) => {
                    s.status = format!("Installed {} to {}", plugin.clap_filename(), dest.display());
                    s.rescan_needed = true;
                }
                Err(e) => {
                    s.status = format!("{} install failed: {e}", plugin.name());
                }
            }
        }
    });
}

fn asset_matches_os(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    if !(n.ends_with(".zip") || n.ends_with(".tar.gz") || n.ends_with(".clap")) {
        return false;
    }
    if cfg!(target_os = "macos") {
        n.contains("macos") || n.contains("darwin") || n.contains("osx")
    } else if cfg!(windows) {
        n.contains("windows") || n.contains("win64") || n.contains("win-")
    } else {
        n.contains("linux")
    }
}

fn download_and_install(plugin: EcosystemPlugin) -> Result<PathBuf, String> {
    let clap_dir = user_clap_dir().ok_or_else(|| "could not determine CLAP directory".to_string())?;
    std::fs::create_dir_all(&clap_dir).map_err(|e| format!("mkdir {}: {e}", clap_dir.display()))?;

    let api_url = format!("https://api.github.com/repos/{}/releases/latest", plugin.repo());
    let body = ureq::get(&api_url)
        .header("User-Agent", "Moan-Studio-Ecosystem-Installer")
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("GitHub API request failed: {e}"))?
        .into_body()
        .read_to_string()
        .map_err(|e| format!("read JSON failed: {e}"))?;

    let json: serde_json::Value =
        serde_json::from_str(&body).map_err(|e| format!("parse JSON failed: {e}"))?;
    let assets = json
        .get("assets")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "no assets in latest release".to_string())?;

    let chosen = assets
        .iter()
        .find(|a| {
            a.get("name")
                .and_then(|n| n.as_str())
                .map(asset_matches_os)
                .unwrap_or(false)
        })
        .ok_or_else(|| "no matching OS release archive found yet".to_string())?;

    let asset_name = chosen["name"].as_str().unwrap_or("release.zip").to_string();
    let dl_url = chosen["browser_download_url"]
        .as_str()
        .ok_or_else(|| "missing browser_download_url".to_string())?;

    if let Ok(mut s) = state().lock() {
        s.status = format!("Downloading {asset_name}…");
    }

    let mut bytes = Vec::new();
    ureq::get(dl_url)
        .header("User-Agent", "Moan-Studio-Ecosystem-Installer")
        .call()
        .map_err(|e| format!("download failed: {e}"))?
        .into_body()
        .as_reader()
        .take(256 * 1024 * 1024)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("read download failed: {e}"))?;

    let target_name = plugin.clap_filename();
    if asset_name.to_ascii_lowercase().ends_with(".zip") {
        extract_clap_from_zip(&bytes, target_name, &clap_dir)?;
    } else if asset_name.to_ascii_lowercase().ends_with(".tar.gz") {
        extract_clap_from_targz(&bytes, target_name, &clap_dir)?;
    } else {
        std::fs::write(clap_dir.join(target_name), &bytes)
            .map_err(|e| format!("write {target_name}: {e}"))?;
    }

    Ok(clap_dir.join(target_name))
}

fn relative_from_clap<'a>(path: &'a str, target_name: &'a str) -> Option<&'a str> {
    let norm = path.replace('\\', "/");
    let needle = format!("{target_name}/");
    if let Some(pos) = norm.find(&needle) {
        return Some(&path[pos..]);
    }
    if norm.ends_with(target_name) {
        return Some(target_name);
    }
    None
}

fn extract_clap_from_zip(bytes: &[u8], target_name: &str, dest_dir: &Path) -> Result<(), String> {
    let cursor = std::io::Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(cursor).map_err(|e| format!("zip open: {e}"))?;
    let mut extracted = 0usize;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| format!("zip entry: {e}"))?;
        let name = file.name().map_err(|e| format!("zip name: {e}"))?.into_owned();
        let Some(rel) = relative_from_clap(&name, target_name) else { continue };
        let out_path = dest_dir.join(rel);
        if file.is_dir() {
            std::fs::create_dir_all(&out_path).map_err(|e| format!("mkdir: {e}"))?;
        } else {
            if let Some(p) = out_path.parent() {
                std::fs::create_dir_all(p).map_err(|e| format!("mkdir: {e}"))?;
            }
            let mut out = std::fs::File::create(&out_path).map_err(|e| format!("create: {e}"))?;
            std::io::copy(&mut file, &mut out).map_err(|e| format!("copy: {e}"))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if let Some(mode) = file.unix_mode() {
                    let _ = std::fs::set_permissions(&out_path, std::fs::Permissions::from_mode(mode));
                }
            }
            extracted += 1;
        }
    }
    if extracted == 0 {
        return Err(format!("{target_name} not found in archive"));
    }
    Ok(())
}

fn extract_clap_from_targz(bytes: &[u8], target_name: &str, dest_dir: &Path) -> Result<(), String> {
    let gz = flate2::read::GzDecoder::new(std::io::Cursor::new(bytes));
    let mut archive = tar::Archive::new(gz);
    let mut extracted = 0usize;
    for entry in archive.entries().map_err(|e| format!("tar entries: {e}"))? {
        let mut entry = entry.map_err(|e| format!("tar entry: {e}"))?;
        let path_str = entry
            .path()
            .map_err(|e| format!("tar path: {e}"))?
            .to_string_lossy()
            .into_owned();
        let Some(rel) = relative_from_clap(&path_str, target_name) else { continue };
        let out_path = dest_dir.join(rel);
        if let Some(p) = out_path.parent() {
            std::fs::create_dir_all(p).map_err(|e| format!("mkdir: {e}"))?;
        }
        entry.unpack(&out_path).map_err(|e| format!("unpack: {e}"))?;
        extracted += 1;
    }
    if extracted == 0 {
        return Err(format!("{target_name} not found in tar.gz"));
    }
    Ok(())
}

/// Compact 1-click PMS + VRIL ecosystem install bar for Moan's Plug-in Manager.
/// Returns `true` if a plugin just finished installing and a CLAP rescan should run.
pub fn draw_ecosystem_bar(ui: &mut egui::Ui) -> bool {
    let pms_ok = is_installed(EcosystemPlugin::Pms);
    let vril_ok = is_installed(EcosystemPlugin::Vril);
    let (busy, status) = state()
        .lock()
        .map(|s| (s.busy, s.status.clone()))
        .unwrap_or((false, String::new()));

    egui::Frame::new()
        .fill(Color32::from_rgb(0x16, 0x1c, 0x2a))
        .stroke(egui::Stroke::new(1.0, Color32::from_rgb(0x2a, 0x4b, 0x5c)))
        .corner_radius(6.0)
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("PURE-RUST ECOSYSTEM")
                        .strong()
                        .size(11.0)
                        .color(Color32::from_rgb(0x5e, 0xea, 0xd4)),
                );
                ui.separator();

                if pms_ok {
                    ui.label(RichText::new("✓ PMS.clap Ready").color(Color32::from_rgb(0x4a, 0xde, 0x80)));
                } else if ui
                    .add_enabled(!busy, egui::Button::new("⬇ Install PMS (100 Instruments)"))
                    .on_hover_text(EcosystemPlugin::Pms.summary())
                    .clicked()
                {
                    start_install(EcosystemPlugin::Pms);
                }

                if vril_ok {
                    ui.label(RichText::new("✓ VRIL.clap Ready").color(Color32::from_rgb(0x4a, 0xde, 0x80)));
                } else if ui
                    .add_enabled(!busy, egui::Button::new("⬇ Install VRIL (3D Stage & Amps)"))
                    .on_hover_text(EcosystemPlugin::Vril.summary())
                    .clicked()
                {
                    start_install(EcosystemPlugin::Vril);
                }

                if !status.is_empty() {
                    ui.separator();
                    ui.label(RichText::new(status).size(11.0).color(Color32::from_rgb(0x94, 0xa3, 0xb8)));
                }
            });
        });

    take_rescan_needed()
}
