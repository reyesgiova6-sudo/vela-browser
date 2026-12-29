//! Actualizador de Vela basado en GitHub Releases.
//!
//! Comprueba `releases/latest`, compara versiones, descarga el ZIP (modo
//! Vela.exe) o la DLL (lanzador local) y aplica el reemplazo de forma segura:
//! renombra el archivo en uso, coloca el nuevo y deja que la app se reinicie.
//!
//! Solo se conecta a la API de GitHub y al enlace de descarga de la release.
//! Se puede desactivar la comprobación automática en Ajustes.

use std::fs::{self, File};
use std::io::{Cursor, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::store;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const DEFAULT_API_URL: &str =
    "https://api.github.com/repos/reyesgiova6-sudo/vela-browser/releases/latest";
const MAX_JSON: u64 = 2 * 1024 * 1024;
const MAX_DOWNLOAD: u64 = 96 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseInfo {
    pub version: String,
    pub tag: String,
    pub notes: String,
    pub published_at: String,
    pub html_url: String,
    pub zip_url: Option<String>,
    pub zip_size: u64,
    pub dll_url: Option<String>,
    pub dll_size: u64,
    /// Manifiesto SHA-256 y su firma Ed25519 (assets de la Release).
    pub sums_url: Option<String>,
    pub sig_url: Option<String>,
}

#[derive(Clone, Debug)]
pub enum ReleaseCheck {
    Available(ReleaseInfo),
    UpToDate { latest: String },
    Error(String),
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateArtifact {
    pub path: String,
    pub kind: String,
    pub version: String,
    pub size: u64,
}

#[derive(Clone, Debug)]
pub enum DownloadResult {
    Ready(UpdateArtifact),
    Error(String),
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateState {
    /// idle | checking | available | uptodate | downloading | ready | applying | error
    pub status: String,
    pub current_version: String,
    pub latest_version: String,
    pub notes: String,
    pub published_at: String,
    pub html_url: String,
    pub asset_name: String,
    pub asset_size: u64,
    pub error: String,
    pub mode: String,
    pub can_self_update: bool,
}

impl Default for UpdateState {
    fn default() -> Self {
        Self {
            status: "idle".into(),
            current_version: CURRENT_VERSION.into(),
            latest_version: String::new(),
            notes: String::new(),
            published_at: String::new(),
            html_url: String::new(),
            asset_name: String::new(),
            asset_size: 0,
            error: String::new(),
            mode: current_mode().into(),
            can_self_update: true,
        }
    }
}

/// En el lanzador local (Python + vela.dll) VELA_HOST_SCRIPT está definido.
pub fn is_dll_mode() -> bool {
    std::env::var("VELA_HOST_SCRIPT")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
}

pub fn current_mode() -> &'static str {
    if is_dll_mode() {
        "dll"
    } else {
        "exe"
    }
}

fn api_url() -> String {
    std::env::var("VELA_UPDATE_API_URL")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| v.starts_with("http://") || v.starts_with("https://"))
        .unwrap_or_else(|| DEFAULT_API_URL.to_string())
}

fn user_agent() -> String {
    format!(
        "Vela/{} (+https://github.com/reyesgiova6-sudo/vela-browser)",
        CURRENT_VERSION
    )
}

fn curl_executable() -> PathBuf {
    if let Ok(root) = std::env::var("SystemRoot") {
        let p = PathBuf::from(root).join("System32").join("curl.exe");
        if p.exists() {
            return p;
        }
    }
    PathBuf::from("curl.exe")
}

/// Descarga una URL a un archivo usando el `curl.exe` firmado que incluye Windows 10/11.
/// Evita dependencias TLS pesadas y usa el almacén de certificados del sistema.
fn curl_fetch(url: &str, dest: &Path, max_bytes: u64) -> Result<u64, String> {
    let _ = fs::remove_file(dest);
    let max_text = max_bytes.to_string();
    let accept = "Accept: application/vnd.github+json, application/octet-stream;q=0.9, */*;q=0.8";
    let ua = user_agent();
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let output = Command::new(curl_executable())
        .args([
            "-fsSL",
            "--connect-timeout",
            "10",
            "--max-time",
            "120",
            "--max-filesize",
            &max_text,
            "-A",
            &ua,
            "-H",
            accept,
            "-o",
        ])
        .arg(dest)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("No se pudo ejecutar curl.exe: {e}"))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        let last = err.lines().last().unwrap_or("").trim().chars().take(180).collect::<String>();
        let _ = fs::remove_file(dest);
        let code = output.status.code().unwrap_or(-1);
        return Err(if last.is_empty() {
            format!("No se pudo conectar con GitHub (curl código {code}).")
        } else {
            format!("No se pudo conectar con GitHub (curl {code}): {last}")
        });
    }
    let size = fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
    if size == 0 {
        let _ = fs::remove_file(dest);
        return Err("GitHub devolvió una respuesta vacía.".into());
    }
    if size > max_bytes {
        let _ = fs::remove_file(dest);
        return Err("La respuesta es demasiado grande.".into());
    }
    Ok(size)
}

fn http_get(url: &str, max_bytes: u64) -> Result<Vec<u8>, String> {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = std::env::temp_dir().join(format!("vela-http-{}-{nanos}.tmp", std::process::id()));
    let result = curl_fetch(url, &tmp, max_bytes).and_then(|_| {
        fs::read(&tmp).map_err(|e| format!("No se pudo leer la respuesta: {e}"))
    });
    let _ = fs::remove_file(&tmp);
    result
}

fn parse_versions(version: &str) -> Vec<u64> {
    version
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['.', '-', '+'])
        .take(4)
        .map(|part| {
            part.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse::<u64>()
                .unwrap_or(0)
        })
        .collect()
}

/// Devuelve true si `candidate` es una versión semver numérica mayor que `current`.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let a = parse_versions(candidate);
    let b = parse_versions(current);
    let len = a.len().max(b.len());
    for i in 0..len {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        if x != y {
            return x > y;
        }
    }
    false
}

fn sanitize_tag(tag: &str) -> String {
    tag.trim()
        .trim_start_matches(['v', 'V'])
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' })
        .take(40)
        .collect()
}

/// Consulta GitHub Releases y decide si hay una versión más nueva.
pub fn check() -> ReleaseCheck {
    let body = match http_get(&api_url(), MAX_JSON) {
        Ok(b) => b,
        Err(e) => return ReleaseCheck::Error(e),
    };
    let value: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(_) => return ReleaseCheck::Error("La respuesta de GitHub no es JSON válido.".into()),
    };
    let tag = value.get("tag_name").and_then(Value::as_str).unwrap_or("").trim().to_string();
    let latest = tag.trim_start_matches(['v', 'V']).to_string();
    if latest.is_empty() || !latest.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
        return ReleaseCheck::Error("La release no tiene una versión válida.".into());
    }

    let assets = value.get("assets").and_then(Value::as_array).cloned().unwrap_or_default();
    let find_asset = |name: &str| -> Option<(String, u64)> {
        assets.iter().find_map(|a| {
            let n = a.get("name").and_then(Value::as_str).unwrap_or("");
            if n.eq_ignore_ascii_case(name) {
                let url = a.get("browser_download_url").and_then(Value::as_str).unwrap_or("").to_string();
                let size = a.get("size").and_then(Value::as_u64).unwrap_or(0);
                if url.starts_with("http://") || url.starts_with("https://") {
                    return Some((url, size));
                }
            }
            None
        })
    };
    let (zip_url, zip_size) = match find_asset("Vela-windows-x64.zip") {
        Some((u, s)) => (Some(u), s),
        None => (None, 0),
    };
    let (dll_url, dll_size) = match find_asset("vela.dll") {
        Some((u, s)) => (Some(u), s),
        None => (None, 0),
    };
    let sums_url = find_asset("SHA256SUMS.txt").map(|(u, _)| u);
    let sig_url = find_asset("SHA256SUMS.txt.sig").map(|(u, _)| u);
    if zip_url.is_none() && dll_url.is_none() {
        return ReleaseCheck::Error("La release no contiene archivos para Windows.".into());
    }

    let notes_full = value.get("body").and_then(Value::as_str).unwrap_or("").trim().to_string();
    let notes: String = notes_full.chars().take(2600).collect();
    let info = ReleaseInfo {
        version: latest.clone(),
        tag,
        notes,
        published_at: value.get("published_at").and_then(Value::as_str).unwrap_or("").to_string(),
        html_url: value.get("html_url").and_then(Value::as_str).unwrap_or("").to_string(),
        zip_url,
        zip_size,
        dll_url,
        dll_size,
        sums_url,
        sig_url,
    };
    if is_newer(&latest, CURRENT_VERSION) {
        ReleaseCheck::Available(info)
    } else {
        ReleaseCheck::UpToDate { latest }
    }
}

fn update_dir() -> PathBuf {
    let dir = store::global_data_root().join("updates");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn looks_like_pe(bytes: &[u8]) -> bool {
    bytes.len() >= 2 && &bytes[..2] == b"MZ"
}

/// Clave pública Ed25519 (32 bytes en base64) que verifica `SHA256SUMS.txt.sig`.
/// La privada solo existe como secreto de GitHub Actions (VELA_SIGNING_KEY).
const SIGNING_PUBKEY_B64: &str = "T0ihNCwUD5wjBBf3u7uknpwQ3nztGX9tS3XpE1t+1zs=";

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest.iter() {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

/// Comprueba la firma Ed25519 del manifiesto y que el SHA-256 del artefacto
/// coincida con la entrada `asset_name` del manifiesto firmado.
fn verify_manifest(
    pubkey_b64: &str,
    manifest: &[u8],
    signature_b64: &str,
    asset_name: &str,
    artifact_bytes: &[u8],
) -> Result<(), String> {
    use base64::Engine as _;
    use ed25519_dalek::{Signature, VerifyingKey};
    let engine = base64::engine::general_purpose::STANDARD;
    let pk_raw = engine
        .decode(pubkey_b64.trim())
        .map_err(|_| "clave pública de firma inválida.".to_string())?;
    let pk: [u8; 32] = pk_raw
        .try_into()
        .map_err(|_| "clave pública de firma inválida.".to_string())?;
    let sig_raw = engine
        .decode(signature_b64.trim())
        .map_err(|_| "firma de la release ilegible.".to_string())?;
    let sig_bytes: [u8; 64] = sig_raw
        .try_into()
        .map_err(|_| "firma de la release con tamaño incorrecto.".to_string())?;
    let verifying = VerifyingKey::from_bytes(&pk)
        .map_err(|_| "clave pública de firma inválida.".to_string())?;
    let signature = Signature::from_bytes(&sig_bytes);
    verifying.verify_strict(manifest, &signature).map_err(|_| {
        "la firma de la release no es válida (el manifiesto pudo haber sido alterado).".to_string()
    })?;
    let manifest_text = std::str::from_utf8(manifest)
        .map_err(|_| "manifiesto de la release ilegible.".to_string())?;
    let expected = manifest_text
        .lines()
        .find_map(|line| {
            let mut parts = line.split_whitespace();
            let hash = parts.next()?.to_ascii_lowercase();
            let name = parts.next()?.trim_start_matches('*');
            if name == asset_name && hash.len() == 64 {
                Some(hash)
            } else {
                None
            }
        })
        .ok_or_else(|| format!("la release firmada no incluye el archivo {asset_name}."))?;
    let actual = sha256_hex(artifact_bytes);
    if actual != expected {
        return Err(format!(
            "el SHA-256 de {asset_name} no coincide con el manifiesto firmado."
        ));
    }
    Ok(())
}

/// Descarga `SHA256SUMS.txt` y su firma de la Release y verifica `bytes`.
fn verify_release_artifact(
    info: &ReleaseInfo,
    asset_name: &str,
    bytes: &[u8],
    pubkey_b64: &str,
) -> Result<(), String> {
    let sums_url = info.sums_url.as_deref().ok_or_else(|| {
        "La release no publica SHA256SUMS.txt; no se puede verificar la actualización.".to_string()
    })?;
    let sig_url = info.sig_url.as_deref().ok_or_else(|| {
        "La release no publica SHA256SUMS.txt.sig; no se puede verificar la actualización."
            .to_string()
    })?;
    let manifest = http_get(sums_url, MAX_JSON)?;
    let signature = http_get(sig_url, MAX_JSON)?;
    let signature_text = std::str::from_utf8(&signature)
        .map_err(|_| "firma de la release ilegible.".to_string())?;
    verify_manifest(pubkey_b64, &manifest, signature_text, asset_name, bytes)
}

/// Descarga la actualización, verifica la firma Ed25519 del manifiesto y el
/// SHA-256 del archivo, y la deja lista en `updates/`. En modo `.exe` extrae
/// `Vela.exe` del ZIP; en modo DLL descarga `vela.dll`.
pub fn download(info: &ReleaseInfo, dll_mode: bool) -> DownloadResult {
    download_with_key(info, dll_mode, SIGNING_PUBKEY_B64)
}

fn download_with_key(info: &ReleaseInfo, dll_mode: bool, pubkey_b64: &str) -> DownloadResult {
    let version = sanitize_tag(&info.version);
    let dir = update_dir();
    if dll_mode {
        let Some(url) = info.dll_url.as_deref() else {
            return DownloadResult::Error(
                "Esta release no publica vela.dll; descarga el ZIP manualmente.".into(),
            );
        };
        let path = dir.join(format!("vela-{version}.dll"));
        let size = match curl_fetch(url, &path, MAX_DOWNLOAD) {
            Ok(n) => n,
            Err(e) => return DownloadResult::Error(e),
        };
        let bytes = match fs::read(&path) {
            Ok(b) => b,
            Err(e) => {
                let _ = fs::remove_file(&path);
                return DownloadResult::Error(format!("No se pudo leer la descarga: {e}"));
            }
        };
        if !looks_like_pe(&bytes) {
            let _ = fs::remove_file(&path);
            return DownloadResult::Error("El archivo descargado no es una DLL válida.".into());
        }
        if let Err(e) = verify_release_artifact(info, "vela.dll", &bytes, pubkey_b64) {
            let _ = fs::remove_file(&path);
            return DownloadResult::Error(format!("No se pudo verificar la actualización: {e}"));
        }
        return DownloadResult::Ready(UpdateArtifact {
            path: path.to_string_lossy().to_string(),
            kind: "dll".into(),
            version: info.version.clone(),
            size,
        });
    }

    let Some(url) = info.zip_url.as_deref() else {
        return DownloadResult::Error("La release no incluye Vela-windows-x64.zip.".into());
    };
    let zip_tmp = dir.join(format!("Vela-{version}.zip.part"));
    if let Err(e) = curl_fetch(url, &zip_tmp, MAX_DOWNLOAD) {
        return DownloadResult::Error(e);
    }
    let zip_bytes = match fs::read(&zip_tmp) {
        Ok(b) => b,
        Err(e) => {
            let _ = fs::remove_file(&zip_tmp);
            return DownloadResult::Error(format!("No se pudo leer el ZIP descargado: {e}"));
        }
    };
    let _ = fs::remove_file(&zip_tmp);
    if let Err(e) = verify_release_artifact(info, "Vela-windows-x64.zip", &zip_bytes, pubkey_b64) {
        return DownloadResult::Error(format!("No se pudo verificar la actualización: {e}"));
    }
    let mut archive = match zip::ZipArchive::new(Cursor::new(zip_bytes)) {
        Ok(a) => a,
        Err(e) => return DownloadResult::Error(format!("El ZIP de la actualización no es válido: {e}")),
    };
    let mut exe_bytes: Option<Vec<u8>> = None;
    for i in 0..archive.len() {
        let Ok(mut entry) = archive.by_index(i) else { continue };
        let name = entry
            .name()
            .map(|n| n.replace('\\', "/"))
            .unwrap_or_default();
        let file_name = name.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
        if file_name == "vela.exe" {
            let mut data = Vec::new();
            if entry.take(MAX_DOWNLOAD).read_to_end(&mut data).is_err() {
                return DownloadResult::Error("No se pudo leer Vela.exe del ZIP.".into());
            }
            exe_bytes = Some(data);
            break;
        }
    }
    drop(archive);
    let Some(data) = exe_bytes else {
        return DownloadResult::Error("El ZIP no contiene Vela.exe.".into());
    };
    if !looks_like_pe(&data) {
        return DownloadResult::Error("Vela.exe del ZIP no parece un ejecutable válido.".into());
    }
    let path = dir.join(format!("Vela-{version}.exe"));
    if let Err(e) = fs::write(&path, &data) {
        return DownloadResult::Error(format!("No se pudo guardar la actualización: {e}"));
    }
    DownloadResult::Ready(UpdateArtifact {
        path: path.to_string_lossy().to_string(),
        kind: "exe".into(),
        version: info.version.clone(),
        size: data.len() as u64,
    })
}

fn dll_target_path() -> Result<PathBuf, String> {
    if let Ok(path) = std::env::var("VELA_DLL") {
        let path = path.trim();
        if !path.is_empty() {
            return Ok(PathBuf::from(path));
        }
    }
    if let Ok(script) = std::env::var("VELA_HOST_SCRIPT") {
        let script = PathBuf::from(script.trim());
        if let Some(dir) = script.parent() {
            return Ok(dir.join("vela.dll"));
        }
    }
    Err("No se encontró la ubicación de vela.dll.".into())
}

/// Reemplaza `target` por `replacement` renombrando el archivo en uso.
/// Devuelve la ruta de respaldo (`*.old.*`) que queda en disco.
fn swap_file(target: &Path, replacement: &Path, old_name: String) -> Result<PathBuf, String> {
    let dir = target
        .parent()
        .ok_or_else(|| "El archivo de destino no tiene carpeta.".to_string())?;
    let tmp = dir.join("Vela.update.tmp");
    fs::copy(replacement, &tmp).map_err(|e| {
        format!(
            "No se pudo escribir en la carpeta de Vela (¿está en una ubicación protegida?): {e}"
        )
    })?;
    let old = dir.join(old_name);
    let _ = fs::remove_file(&old);
    if let Err(e) = fs::rename(target, &old) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("No se pudo preparar el reemplazo: {e}"));
    }
    if let Err(e) = fs::rename(&tmp, target) {
        let _ = fs::rename(&old, target);
        let _ = fs::remove_file(&tmp);
        return Err(format!("No se pudo colocar la nueva versión: {e}"));
    }
    Ok(old)
}

/// Aplica una actualización descargada. Devuelve la ruta del archivo antiguo.
pub fn apply(artifact: &UpdateArtifact) -> Result<PathBuf, String> {
    let new_path = PathBuf::from(&artifact.path);
    if !new_path.exists() {
        return Err("El archivo de actualización ya no existe; vuelve a descargarlo.".into());
    }
    match artifact.kind.as_str() {
        "dll" => {
            let target = dll_target_path()?;
            if !target.exists() {
                return Err("No se encontró vela.dll para actualizar.".into());
            }
            swap_file(&target, &new_path, "vela.old.dll".into())
        }
        "exe" => {
            if is_dll_mode() {
                return Err("Estás usando el lanzador local; la actualización debe ser de vela.dll.".into());
            }
            let exe = std::env::current_exe().map_err(|e| format!("No se pudo localizar Vela.exe: {e}"))?;
            let stem = exe.file_stem().and_then(|s| s.to_str()).unwrap_or("Vela");
            swap_file(&exe, &new_path, format!("{stem}.old.exe"))
        }
        _ => Err("Tipo de actualización desconocido.".into()),
    }
}

/// Limpia respaldos antiguos y descargas viejas. Se llama al iniciar.
pub fn cleanup_stale() {
    if !is_dll_mode() {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let stem = exe.file_stem().and_then(|s| s.to_str()).unwrap_or("Vela");
                let _ = fs::remove_file(dir.join(format!("{stem}.old.exe")));
                let _ = fs::remove_file(dir.join("Vela.update.tmp"));
            }
        }
    } else if let Ok(target) = dll_target_path() {
        if let Some(dir) = target.parent() {
            let _ = fs::remove_file(dir.join("vela.old.dll"));
            let _ = fs::remove_file(dir.join("Vela.update.tmp"));
        }
    }
    // Descargas de más de 14 días.
    let dir = store::global_data_root().join("updates");
    if let Ok(entries) = fs::read_dir(&dir) {
        let now = std::time::SystemTime::now();
        for entry in entries.flatten() {
            let path = entry.path();
            let old = entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| now.duration_since(t).ok())
                .map(|d| d.as_secs() > 14 * 86_400)
                .unwrap_or(false);
            if old && path.is_file() {
                let _ = fs::remove_file(path);
            }
        }
    }
}

/// Prueba de la mecánica de reemplazo de un ejecutable (sin tocar el Vela real).
pub fn apply_exe_for_test(new_exe: &Path, current_exe: &Path) -> Result<PathBuf, String> {
    let stem = current_exe.file_stem().and_then(|s| s.to_str()).unwrap_or("Vela");
    swap_file(current_exe, new_exe, format!("{stem}.old.exe"))
}

/// Utilidad para pruebas: crea un ZIP con un Vela.exe de prueba que empieza por MZ.
#[allow(dead_code)]
pub fn write_test_zip(path: &Path, exe_bytes: &[u8]) -> Result<(), String> {
    let file = fs::File::create(path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("Vela.exe", options).map_err(|e| e.to_string())?;
    zip.write_all(exe_bytes).map_err(|e| e.to_string())?;
    zip.finish().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compara_versiones() {
        assert!(is_newer("0.3.0", "0.2.0"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(is_newer("0.10.0", "0.9.1"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("0.1.9", "0.2.0"));
        assert!(!is_newer("v0.2.0-beta", "0.2.0"));
    }

    #[test]
    fn reemplaza_ejecutable_y_deja_respaldo() {
        let dir = std::env::temp_dir().join(format!("vela-updater-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let current = dir.join("Vela.exe");
        let new = dir.join("new.exe");
        fs::write(&current, b"OLD-BINARY").unwrap();
        fs::write(&new, b"NEW-BINARY").unwrap();
        let old = apply_exe_for_test(&new, &current).unwrap();
        assert_eq!(fs::read(&current).unwrap(), b"NEW-BINARY");
        assert_eq!(fs::read(&old).unwrap(), b"OLD-BINARY");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn descarga_zip_y_dll_desde_un_servidor_local() {
        use base64::Engine as _;
        use ed25519_dalek::{Signer, SigningKey};
        use std::io::{Read, Write};
        use std::net::TcpListener;
        use std::sync::Arc;

        let root = std::env::temp_dir().join(format!("vela-updater-e2e-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let zip_path = root.join("fixture.zip");
        let exe_bytes = {
            let mut v = b"MZ".to_vec();
            v.extend(std::iter::repeat(b'X').take(4000));
            v
        };
        write_test_zip(&zip_path, &exe_bytes).unwrap();
        let zip_bytes = fs::read(&zip_path).unwrap();
        let dll_bytes = {
            let mut v = b"MZ".to_vec();
            v.extend(std::iter::repeat(b'D').take(3000));
            v
        };
        // Clave de prueba: el test firma su propio manifiesto y verifica con su clave pública.
        let signing = SigningKey::from_bytes(&[7u8; 32]);
        let engine = base64::engine::general_purpose::STANDARD;
        let pubkey_b64 = engine.encode(signing.verifying_key().to_bytes());
        let manifest = format!(
            "{}  Vela-windows-x64.zip\n{}  vela.dll\n",
            sha256_hex(&zip_bytes),
            sha256_hex(&dll_bytes)
        );
        let sig_b64 = engine.encode(signing.sign(manifest.as_bytes()).to_bytes());
        // Un manifiesto manipulado o un archivo alterado deben rechazarse.
        assert!(verify_manifest(&pubkey_b64, manifest.as_bytes(), &sig_b64, "vela.dll", &dll_bytes).is_ok());
        assert!(verify_manifest(&pubkey_b64, manifest.as_bytes(), &sig_b64, "vela.dll", b"MZ-alterado").is_err());
        let other_manifest = manifest.replace("vela.dll", "otro.dll");
        assert!(verify_manifest(&pubkey_b64, other_manifest.as_bytes(), &sig_b64, "otro.dll", &dll_bytes).is_err());

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let json = format!(
            r#"{{"tag_name":"v99.0.0","body":"Novedades de prueba","published_at":"2026-12-27T00:00:00Z","html_url":"https://example.com/release","assets":[{{"name":"Vela-windows-x64.zip","size":{},"browser_download_url":"http://127.0.0.1:{port}/Vela-test.zip"}},{{"name":"vela.dll","size":{},"browser_download_url":"http://127.0.0.1:{port}/vela-test.dll"}},{{"name":"SHA256SUMS.txt","size":{},"browser_download_url":"http://127.0.0.1:{port}/SHA256SUMS.txt"}},{{"name":"SHA256SUMS.txt.sig","size":{},"browser_download_url":"http://127.0.0.1:{port}/SHA256SUMS.txt.sig"}}]}}"#,
            zip_bytes.len(),
            dll_bytes.len(),
            manifest.len(),
            sig_b64.len() + 1
        );
        let json_bytes = Arc::new(json.into_bytes());
        let zip_shared = Arc::new(zip_bytes);
        let dll_shared = Arc::new(dll_bytes);
        let dll_expected = Arc::clone(&dll_shared);
        let manifest_shared = Arc::new(manifest.into_bytes());
        let sig_shared = Arc::new(format!("{sig_b64}\n").into_bytes());
        let server = std::thread::spawn(move || {
            // Peticiones esperadas: latest, zip, sums, firma, dll, sums, firma.
            for _ in 0..7 {
                let Ok((mut stream, _)) = listener.accept() else { break };
                let mut buf = [0u8; 2048];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let (ctype, body): (&str, &Arc<Vec<u8>>) = if req.starts_with("GET /latest") {
                    ("application/json", &json_bytes)
                } else if req.starts_with("GET /Vela-test.zip") {
                    ("application/zip", &zip_shared)
                } else if req.starts_with("GET /vela-test.dll") {
                    ("application/octet-stream", &dll_shared)
                } else if req.starts_with("GET /SHA256SUMS.txt.sig") {
                    ("text/plain", &sig_shared)
                } else {
                    ("text/plain", &manifest_shared)
                };
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(body);
                let _ = stream.flush();
            }
        });

        std::env::set_var("VELA_UPDATE_API_URL", format!("http://127.0.0.1:{port}/latest"));
        std::env::set_var("VELA_DATA_DIR", &root);
        let info = match check() {
            ReleaseCheck::Available(info) => info,
            ReleaseCheck::UpToDate { latest } => panic!("se esperaba versión nueva, llegó {latest}"),
            ReleaseCheck::Error(e) => panic!("error de comprobación: {e}"),
        };
        assert_eq!(info.version, "99.0.0");
        assert!(info.notes.contains("Novedades"));
        assert!(info.sums_url.is_some() && info.sig_url.is_some());
        let zip_art = match download_with_key(&info, false, &pubkey_b64) {
            DownloadResult::Ready(a) => a,
            DownloadResult::Error(e) => panic!("error descargando zip: {e}"),
        };
        assert_eq!(fs::read(&zip_art.path).unwrap(), exe_bytes);
        let dll_art = match download_with_key(&info, true, &pubkey_b64) {
            DownloadResult::Ready(a) => a,
            DownloadResult::Error(e) => panic!("error descargando dll: {e}"),
        };
        assert_eq!(fs::read(&dll_art.path).unwrap(), *dll_expected);
        // Aplicar el exe descargado sobre un ejecutable de prueba.
        let current = root.join("Vela.exe");
        fs::write(&current, b"OLD").unwrap();
        let old = apply_exe_for_test(&PathBuf::from(&zip_art.path), &current).unwrap();
        assert_eq!(fs::read(&current).unwrap(), exe_bytes);
        assert_eq!(fs::read(&old).unwrap(), b"OLD");

        std::env::remove_var("VELA_UPDATE_API_URL");
        std::env::remove_var("VELA_DATA_DIR");
        let _ = server.join();
        let _ = fs::remove_dir_all(&root);
    }
}
