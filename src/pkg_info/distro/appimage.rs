use crate::pkg_info::common::{Architecture, DistroType, Package, PackageFile};
use serde::{Deserialize, Serialize};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AppImageConfig {
  pub enabled: bool,
  pub update_information: Option<String>,
  pub sign_key: Option<String>,
  pub compress: Option<String>,
}

fn icon_rank(path: &Path) -> u32 {
  for component in path.components() {
    let Some(name) = component.as_os_str().to_str() else { continue };
    if name == "scalable" {
      return 0;
    }
    if let Some((width, _)) = name.split_once('x') {
      if let Ok(size) = width.parse::<u32>() {
        return size;
      }
    }
  }
  0
}

fn find_icon(pkg: &Package, icon_name: &str) -> Option<(PathBuf, String)> {
  let mut best: Option<(u32, &PackageFile)> = None;
  for file in &pkg.common.files {
    let dest = &file.destination;
    let rel = dest.strip_prefix("/").unwrap_or(dest);
    if !rel.starts_with("usr/share/icons") {
      continue;
    }
    let matches_name = dest.file_stem().and_then(|s| s.to_str()) == Some(icon_name);
    if !matches_name {
      continue;
    }
    let rank = icon_rank(dest);
    if best.as_ref().is_none_or(|(current, _)| rank > *current) {
      best = Some((rank, file));
    }
  }
  if best.is_none() {
    for file in &pkg.common.files {
      let dest = &file.destination;
      let rel = dest.strip_prefix("/").unwrap_or(dest);
      if rel.starts_with("usr/share/icons") {
        let rank = icon_rank(dest);
        if best.as_ref().is_none_or(|(current, _)| rank > *current) {
          best = Some((rank, file));
        }
      }
    }
  }
  best.map(|(_, file)| {
    let ext = file.destination.extension().and_then(|s| s.to_str()).unwrap_or("png");
    (file.source.clone(), format!("{}.{}", icon_name, ext))
  })
}

fn binary_name(pkg: &Package) -> String {
  let exec = pkg.common.desktop.as_ref().and_then(|d| d.exec.clone());
  if let Some(exec) = exec {
    if let Some(first) = exec.split_whitespace().next() {
      let name = first.rsplit('/').next().unwrap_or(first);
      if !name.is_empty() {
        return name.to_string();
      }
    }
  }
  pkg.common.pkgname.clone()
}

fn write_apprun(appdir: &Path, binary: &str) -> std::io::Result<()> {
  let content = format!(
    "#!/bin/sh\n\
     HERE=\"$(dirname \"$(readlink -f \"$0\")\")\"\n\
     export APPDIR=\"$HERE\"\n\
     export LD_LIBRARY_PATH=\"$HERE/usr/lib:$HERE/usr/lib/x86_64-linux-gnu:$HERE/lib${{LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}}\"\n\
     exec \"$HERE/usr/bin/{binary}\" \"$@\"\n"
  );
  let path = appdir.join("AppRun");
  std::fs::write(&path, content)?;
  std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
}

fn stage_appdir(pkg: &Package, source_dir: &Path, appdir: &Path) -> std::io::Result<()> {
  for file in &pkg.common.files {
    let dest = appdir.join(file.destination.strip_prefix("/").unwrap_or(&file.destination));
    if let Some(parent) = dest.parent() {
      std::fs::create_dir_all(parent)?;
    }
    if let Some(target) = &file.symlink {
      let _ = std::os::unix::fs::symlink(target, &dest);
    } else {
      std::fs::copy(source_dir.join(&file.source), &dest)?;
      if file.executable {
        std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(file.effective_mode()))?;
      }
    }
  }
  for dir in &pkg.common.directories {
    std::fs::create_dir_all(appdir.join(dir.path.strip_prefix("/").unwrap_or(&dir.path)))?;
  }
  Ok(())
}

pub fn build_appimage(pkg: &Package, source_dir: &str, out_dir: impl AsRef<Path>) -> std::io::Result<PathBuf> {
  let out_dir = out_dir.as_ref();
  let source_dir = Path::new(source_dir);
  std::fs::create_dir_all(out_dir)?;

  let binary = binary_name(pkg);
  let icon_name = pkg.common.desktop.as_ref().and_then(|d| d.icon.clone()).unwrap_or_else(|| pkg.common.pkgname.clone());
  let icon_name = icon_name.rsplit('/').next().unwrap_or(&icon_name).trim_end_matches(".png").trim_end_matches(".svg").to_string();

  let staging = tempfile::tempdir()?;
  let appdir = staging.path().join("AppDir");
  std::fs::create_dir_all(&appdir)?;
  stage_appdir(pkg, source_dir, &appdir)?;

  if let Some(desktop) = &pkg.common.desktop {
    std::fs::write(appdir.join(pkg.common.desktop_file_name()), desktop.generate())?;
  }

  if let Some((source, dest_name)) = find_icon(pkg, &icon_name) {
    std::fs::copy(source_dir.join(source), appdir.join(&dest_name))?;
    let dir_icon = appdir.join(".DirIcon");
    let _ = std::fs::remove_file(&dir_icon);
    std::os::unix::fs::symlink(&dest_name, &dir_icon)?;
  }

  write_apprun(&appdir, &binary)?;

  let arch = pkg.common.arch.first().unwrap_or(&Architecture::X86x64).to_distro_string(DistroType::Arch);
  let output = out_dir.join(format!("{}-{}-{}-{}.AppImage", pkg.common.pkgname, pkg.common.pkgver, pkg.common.pkgrel, arch));

  let tool = std::env::var("APPIMAGETOOL").unwrap_or_else(|_| "appimagetool".to_string());
  let mut command = Command::new(&tool);
  command.arg("--no-appstream").arg(&appdir).arg(&output);
  command.env("ARCH", &arch);
  if let Some(config) = &pkg.appimage_config {
    if let Some(update) = &config.update_information {
      command.env("UPDATE_INFORMATION", update);
    }
    if let Some(key) = &config.sign_key {
      command.env("SIGN_KEY", key);
    }
    if let Some(compress) = &config.compress {
      command.env("APPIMAGE_COMPRESS", compress);
    }
  }

  let status = command.status().map_err(|e| {
    std::io::Error::new(
      std::io::ErrorKind::NotFound,
      format!("failed to run {tool}: {e}; install appimagetool or set APPIMAGETOOL"),
    )
  })?;
  if !status.success() {
    return Err(std::io::Error::new(std::io::ErrorKind::Other, format!("{tool} exited with {status}")));
  }

  Ok(output)
}
