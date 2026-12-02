use crate::pkg_info::common::{DbusConfig, DistroType, HashAlgorithm, Licence, Package, PackageDir, PackageFile, command_exists, set_permissions, shell_escape, write_dbus_services};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io::Write;
use std::path::Path;
use tar::{Builder as TarBuilder, Header as TarHeader};
use zstd::stream::Encoder as ZstdEncoder;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ArchPackageConfig {
  // Arch-specific fields (from PKGBUILD)
  pub pkgbase: Option<String>, // For split packages
  pub groups: Vec<String>,
  pub makedepends: Vec<String>,
  pub checkdepends: Vec<String>,
  pub optdepends: Vec<String>, // With descriptions
  pub backup: Vec<String>,
  pub options: Vec<BuildOption>,
  pub install: Option<String>, // .install script
  pub changelog: Option<String>,
  pub validpgpkeys: Vec<String>,

  // Arch-specific build flags
  pub cflags: Option<String>,
  pub cxxflags: Option<String>,
  pub ldflags: Option<String>,
  pub buildenv: Vec<BuildEnv>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuildEnv {
  /// Use ccache for faster recompilation
  Ccache,
  /// Use distcc for distributed compilation
  Distcc,
  /// Enable colorized output
  Color,
  /// Enable compiler output during build
  BuildDocs,
  /// Enable fakeroot for package building
  Fakeroot,
  /// Enable integrity checking of source files
  CheckIntegrity,
  /// Run check() function during build
  RunCheck,
  /// Run prepare() function
  RunPrepare,
  /// Sign packages with GPG
  SignPackages,
}

impl BuildEnv {
  /// Parse from makepkg.conf format (e.g., "!distcc" or "distcc")
  pub fn from_str(s: &str) -> Option<Self> {
    match s.trim_matches('!') {
      "ccache" => Some(Self::Ccache),
      "distcc" => Some(Self::Distcc),
      "color" => Some(Self::Color),
      "builddocs" => Some(Self::BuildDocs),
      "fakeroot" => Some(Self::Fakeroot),
      "check_integrity" => Some(Self::CheckIntegrity),
      "run_check" => Some(Self::RunCheck),
      "run_prepare" => Some(Self::RunPrepare),
      "sign_packages" => Some(Self::SignPackages),
      _ => None,
    }
  }

  /// Returns true if this env flag is enabled by default (prefixed with !)
  pub fn default_enabled(&self) -> bool {
    match self {
      Self::Ccache => false,
      Self::Distcc => false,
      Self::Color => true,
      Self::BuildDocs => true,
      Self::Fakeroot => true,
      Self::CheckIntegrity => true,
      Self::RunCheck => true,
      Self::RunPrepare => true,
      Self::SignPackages => false,
    }
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum BuildOption {
  Strip,     // strip symbols
  Docs,      // compress docs
  Libtool,   // fix libtool files
  Zipman,    // compress man pages
  NoExtract, // don't extract source
  #[default]
  NoBuild, // skip build
  NoCheck,   // skip check
  NoDebug,   // skip debug splitting
}

impl std::str::FromStr for BuildOption {
  type Err = String;

  fn from_str(s: &str) -> Result<Self, Self::Err> {
    let s_lower = s.to_lowercase();
    let s_trimmed = s.trim();

    // Handle both with and without '!' prefix for disabled options
    let (name, enabled) = if let Some(stripped) = s_trimmed.strip_prefix('!') { (stripped, false) } else { (s_trimmed, true) };

    let option = match name.to_lowercase().as_str() {
      "strip" | "strip_symbols" => BuildOption::Strip,
      "docs" | "doc" | "compress_docs" => BuildOption::Docs,
      "libtool" | "fix_libtool" => BuildOption::Libtool,
      "zipman" | "compress_man" | "man" => BuildOption::Zipman,
      "noextract" | "no_extract" | "dont_extract" => BuildOption::NoExtract,
      "nobuild" | "no_build" | "skip_build" => BuildOption::NoBuild,
      "nocheck" | "no_check" | "skip_check" => BuildOption::NoCheck,
      "nodebug" | "no_debug" | "skip_debug" | "no_debug_split" => BuildOption::NoDebug,
      _ => {
        return Err(format!(
          "Unknown build option: '{}'. Valid options are: strip, docs, libtool, zipman, noextract, nobuild, nocheck, nodebug",
          s_trimmed
        ));
      }
    };

    // Note: The enabled/disabled flag is handled by the caller.
    // The BuildOption enum itself doesn't track enabled state.
    // You might want to return a tuple or use a wrapper struct.
    Ok(option)
  }
}

impl std::fmt::Display for BuildOption {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    let s = match self {
      BuildOption::Strip => "strip",
      BuildOption::Docs => "docs",
      BuildOption::Libtool => "libtool",
      BuildOption::Zipman => "zipman",
      BuildOption::NoExtract => "noextract",
      BuildOption::NoBuild => "nobuild",
      BuildOption::NoCheck => "nocheck",
      BuildOption::NoDebug => "nodebug",
    };
    write!(f, "{}", s)
  }
}

/// Generate PKGBUILD content directly
pub fn to_pkgbuild_content(package: &Package) -> String {
  let mut content = String::new();

  // Maintainer comment
  if !package.common.maintainer.is_empty() {
    content.push_str(&format!("# Maintainer: {}\n", package.common.maintainer));
  }

  // Basic metadata
  content.push_str(&format!("pkgname=\"{}\"\n", package.common.pkgname));
  content.push_str(&format!("pkgver={}\n", package.common.pkgver));
  content.push_str(&format!("pkgrel={}\n", package.common.pkgrel));

  if let Some(epoch) = package.common.epoch {
    content.push_str(&format!("epoch={}\n", epoch));
  }

  content.push_str(&format!("pkgdesc=\"{}\"\n", package.common.pkgdesc));

  // Architecture
  if !package.common.arch.is_empty() {
    let arch_str: Vec<String> = package.common.arch.iter().map(|a| format!("\"{}\"", a.to_distro_string(DistroType::Arch))).collect();
    content.push_str(&format!("arch=({})\n", arch_str.join(" ")));
  }

  // URL
  if let Some(url) = &package.common.url {
    content.push_str(&format!("url=\"{}\"\n", url));
  }

  // License
  if !package.common.license.is_empty() {
    let license_str: Vec<String> = package.common.license.iter().map(|l| l.to_string()).collect();
    content.push_str(&format!("license=({})\n", license_str.join(" ")));
  }

  // Dependencies
  if !package.common.depends.is_empty() {
    let deps_str: Vec<String> = package.common.depends.iter().map(|d| format!("\"{}\"", d.to_arch_format())).collect();
    content.push_str(&format!("depends=({})\n", deps_str.join(" ")));
  }

  // Sources
  if !package.common.source.is_empty() {
    let sources_str: Vec<String> = package.common.source.iter().map(|s| format!("\"{}\"", s.effective_filename())).collect();
    content.push_str(&format!("source=({})\n", sources_str.join(" ")));
  }

  // Checksums
  if !package.common.source.is_empty() {
    let checksums_str: Vec<String> = package
      .common
      .source
      .iter()
      .map(|s| {
        if s.skip_checksum {
          "\"SKIP\"".to_string()
        } else if let Some(hash) = s.checksums.get(&HashAlgorithm::Sha256) {
          format!("\"{}\"", hash)
        } else {
          "\"SKIP\"".to_string()
        }
      })
      .collect();
    content.push_str(&format!("sha256sums=({})\n", checksums_str.join(" ")));
  }

  // Arch-specific options
  if let Some(arch_config) = &package.arch_config {
    if !arch_config.makedepends.is_empty() {
      let deps_str: Vec<String> = arch_config.makedepends.iter().map(|d| format!("\"{}\"", d)).collect();
      content.push_str(&format!("makedepends=({})\n", deps_str.join(" ")));
    }

    if !arch_config.optdepends.is_empty() {
      let deps_str: Vec<String> = arch_config.optdepends.iter().map(|d| format!("\"{}\"", d)).collect();
      content.push_str(&format!("optdepends=({})\n", deps_str.join(" ")));
    }

    if !arch_config.options.is_empty() {
      let opts_str: Vec<String> = arch_config.options.iter().map(|o| format!("\"{}\"", o)).collect();
      content.push_str(&format!("options=({})\n", opts_str.join(" ")));
    }
  }

  // Package function
  if !package.common.build_script.content.is_empty() {
    content.push_str("\npackage() {\n");

    // Add environment variables
    for (key, value) in &package.common.build_script.environment {
      content.push_str(&format!("\texport {}={}\n", key, shell_escape(value)));
    }

    // Add working directory change
    if let Some(dir) = &package.common.build_script.working_dir {
      content.push_str(&format!("\tcd {}\n", dir.display()));
    }

    // Add commands
    for line in package.common.build_script.content.lines() {
      content.push_str(&format!("\t{}\n", line));
    }

    content.push_str("}\n");
  }

  content
}

/// Generate .PKGINFO content (required for Arch packages)
pub fn to_pkginfo_content(package: &Package) -> String {
  let mut content = String::new();

  // Required fields for PKGINFO v2
  content.push_str(&format!("pkgname = {}\n", package.common.pkgname));
  content.push_str(&format!("pkgbase = {}\n", package.common.pkgname));

  // Version format: epoch:pkgver-pkgrel or pkgver-pkgrel
  let ver = if let Some(epoch) = package.common.epoch {
    if epoch > 0 {
      format!("{}:{}-{}", epoch, package.common.pkgver, package.common.pkgrel)
    } else {
      format!("{}-{}", package.common.pkgver, package.common.pkgrel)
    }
  } else {
    format!("{}-{}", package.common.pkgver, package.common.pkgrel)
  };
  content.push_str(&format!("pkgver = {}\n", ver));

  // xdata (required for PKGINFO v2)
  content.push_str("xdata = pkgtype=pkg\n");

  content.push_str(&format!("pkgdesc = {}\n", package.common.pkgdesc));

  // builddate (required - Unix timestamp)
  let builddate = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
  content.push_str(&format!("builddate = {}\n", builddate));

  // packager (required)
  if !package.common.maintainer.is_empty() {
    content.push_str(&format!("packager = {}\n", package.common.maintainer));
  }

  // Architecture
  if !package.common.arch.is_empty() {
    let arch_str: Vec<String> = package.common.arch.iter().map(|a| a.to_distro_string(DistroType::Arch)).collect();
    content.push_str(&format!("arch = {}\n", arch_str.join(" ")));
  } else {
    content.push_str("arch = any\n");
  }

  // size (placeholder - will be updated with actual size)
  content.push_str("size = 0\n");

  // URL
  if let Some(url) = &package.common.url {
    content.push_str(&format!("url = {}\n", url));
  }

  // License
  if !package.common.license.is_empty() {
    for license in &package.common.license {
      content.push_str(&format!("license = {}\n", license));
    }
  }

  // Dependencies
  for dep in &package.common.depends {
    content.push_str(&format!("depend = {}\n", dep.to_arch_format()));
  }

  content
}

/// Generate .BUILDINFO content (required for Arch packages)
pub fn to_buildinfo_content(pkg: &Package) -> String {
  let mut content = String::new();

  content.push_str(&format!("format = 2\n"));
  content.push_str(&format!("pkgname = {}\n", pkg.common.pkgname));
  content.push_str(&format!("pkgbase = {}\n", pkg.common.pkgname));

  let ver = if let Some(epoch) = pkg.common.epoch {
    format!("{}:{}", epoch, pkg.common.pkgver)
  } else {
    pkg.common.pkgver.to_string()
  };
  content.push_str(&format!("pkgver = {}\n", ver));
  content.push_str(&format!("pkgrel = {}\n", pkg.common.pkgrel));

  let arch_str = pkg.common.arch.first().map(|a| a.to_distro_string(DistroType::Arch)).unwrap_or_else(|| "any".to_string());
  content.push_str(&format!("pkgarch = {}\n", arch_str));

  content.push_str("pkgbuild_sha256sum = unknown\n");

  if !pkg.common.maintainer.is_empty() {
    content.push_str(&format!("packager = {}\n", pkg.common.maintainer));
  }

  content.push_str(&format!("builddate = {}\n", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs()));

  content.push_str("builddir = /tmp\n");
  content.push_str("buildtoolver = upkgm\n");
  content.push_str("buildtoolver = 0.1.0\n");

  content
}

/// Generate .MTREE content using bsdtar format for ALPM compatibility
fn generate_mtree_from_dir(pkgdir: &Path) -> std::io::Result<String> {
  use std::process::Command;
  use std::os::unix::ffi::OsStrExt;
  use std::os::linux::fs::MetadataExt;

  // Get sizes of metadata files
  let pkginfo_size = std::fs::read_to_string(pkgdir.join(".PKGINFO"))?.len();
  let buildinfo_size = std::fs::read_to_string(pkgdir.join(".BUILDINFO"))?.len();

  // Collect all files
  let mut files: Vec<String> = Vec::new();
  let mut dirs: Vec<String> = Vec::new();
  collect_mtree_entries(pkgdir, pkgdir, &mut dirs, &mut files)?;

  // Use bsdtar to generate mtree format
  let mut list_file = std::env::temp_dir();
  list_file.push("mtree_list");
  let list_content = files.join("\0");
  std::fs::write(&list_file, list_content.as_bytes())?;

  let output = Command::new("bsdtar")
    .current_dir(pkgdir)
    .args(&[
      "-cnf", "-",
      "--format=mtree",
      "--options=!all,use-set,type,uid,gid,mode,time,size,sha256,link",
      "--null", "--files-from",
    ])
    .arg(list_file.as_os_str())
    .output()?;

  let _ = std::fs::remove_file(&list_file);

  if !output.status.success() {
    // Fallback to simple mtree if bsdtar fails
    let mut content = String::from("#mtree\n");
    let timestamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as f64;
    content.push_str("/set type=file uid=0 gid=0 mode=644\n");
    content.push_str(&format!("./.BUILDINFO time={} size={}\n", timestamp, buildinfo_size));
    content.push_str(&format!("./.PKGINFO time={} size={}\n", timestamp, pkginfo_size));
    content.push_str("/set type=dir uid=0 gid=0 mode=755\n");
    for dir in &dirs {
      content.push_str(&format!("./{} time={}\n", dir, timestamp));
    }
    content.push_str("/set type=file\n");
    for file in &files {
      let path = pkgdir.join(file);
      if let Ok(metadata) = std::fs::metadata(&path) {
        let mode = metadata.st_mode() & 0o777;
        content.push_str(&format!("./{} time={} mode={:o} type=file size={}\n", file, timestamp, mode, metadata.st_size()));
      }
    }
    return Ok(content);
  }

  let mtree = String::from_utf8_lossy(&output.stdout).to_string();

  // Prepend metadata file entries with correct sizes
  let timestamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as f64;
  let mut result = String::from("#mtree\n");
  result.push_str("/set type=file uid=0 gid=0 mode=644\n");
  result.push_str(&format!("./.BUILDINFO time={} size={}\n", timestamp, buildinfo_size));
  result.push_str(&format!("./.PKGINFO time={} size={}\n", timestamp, pkginfo_size));

  // Add rest of mtree entries, excluding metadata files (they're already added)
  for line in mtree.lines() {
    if !line.is_empty() && !line.starts_with("./.PKGINFO") && !line.starts_with("./.BUILDINFO") && !line.starts_with("./.MTREE") {
      result.push_str(line);
      result.push('\n');
    }
  }

  result.push_str(&format!("./.MTREE time={} size={}\n", timestamp, result.len()));

  Ok(result)
}

fn collect_mtree_entries(root: &Path, current: &Path, dirs: &mut Vec<String>, files: &mut Vec<String>) -> std::io::Result<()> {
  let rel_path = current.strip_prefix(root).unwrap_or(current);
  let rel_str = rel_path.display().to_string();

  if !rel_str.is_empty() && rel_str != "." {
    dirs.push(rel_str.clone());
  }

  for entry in std::fs::read_dir(current)? {
    let entry = entry?;
    let path = entry.path();
    let file_name = path.file_name().and_then(|n| n.to_str());

    if file_name == Some(".filelist") || file_name == Some(".MTREE") || file_name == Some(".PKGINFO") || file_name == Some(".BUILDINFO") {
      continue;
    }

    let rel = path.strip_prefix(root).unwrap_or(&path);
    let rel_str = rel.display().to_string();

    if path.is_dir() {
      collect_mtree_entries(root, &path, dirs, files)?;
    } else {
      files.push(rel_str);
    }
  }

  Ok(())
}

pub fn write_arch_package_tree(pkg: &Package, source_dir: &str, out_dir: impl AsRef<std::path::Path>) -> std::io::Result<()> {
  let out_dir = out_dir.as_ref();
  let source_dir = Path::new(source_dir);
  let pkgdir = out_dir.join("pkg");
  std::fs::create_dir_all(&pkgdir)?;

  // 1. Write PKGBUILD
  let pkgbuild_content = to_pkgbuild_content(pkg);
  std::fs::write(out_dir.join("PKGBUILD"), pkgbuild_content)?;

  // 2. Write .PKGINFO (required for Arch packages)
  let pkginfo_content = to_pkginfo_content(pkg);
  std::fs::write(pkgdir.join(".PKGINFO"), pkginfo_content)?;

  // 3. Write .BUILDINFO (required for Arch packages)
  let buildinfo_content = to_buildinfo_content(pkg);
  std::fs::write(pkgdir.join(".BUILDINFO"), buildinfo_content)?;

  // 4. Write .install file if needed
  if let Some(install_script) = &pkg.common.install_script {
    let install_path = out_dir.join(format!("{}.install", pkg.common.pkgname));
    let mut install_content = String::new();
    if let Some(pre_install) = &install_script.pre_install {
      install_content.push_str("pre_install() {\n");
      install_content.push_str(pre_install);
      install_content.push_str("\n}\n\n");
    }
    if let Some(post_install) = &install_script.post_install {
      install_content.push_str("post_install() {\n");
      install_content.push_str(post_install);
      install_content.push_str("\n}\n\n");
    }
    if let Some(pre_remove) = &install_script.pre_remove {
      install_content.push_str("pre_remove() {\n");
      install_content.push_str(pre_remove);
      install_content.push_str("\n}\n\n");
    }
    if let Some(post_remove) = &install_script.post_remove {
      install_content.push_str("post_remove() {\n");
      install_content.push_str(post_remove);
      install_content.push_str("\n}\n\n");
    }
    if !install_content.is_empty() {
      std::fs::write(install_path, install_content)?;
    }
  }

  // 3. Copy regular files and directories into pkgdir (common)
  for file in &pkg.common.files {
    let dest = pkgdir.join(file.destination.strip_prefix("/").unwrap_or(&file.destination));
    if let Some(parent) = dest.parent() {
      std::fs::create_dir_all(parent)?;
    }
    if let Some(target) = &file.symlink {
      std::os::unix::fs::symlink(target, &dest)?;
    } else {
      let src = source_dir.join(&file.source);
      std::fs::copy(&src, &dest)?;
      // Only set permissions for executable files
      if file.executable {
        set_permissions(&dest, file.effective_mode())?;
      }
    }
  }
  for dir in &pkg.common.directories {
    let path = pkgdir.join(dir.path.strip_prefix("/").unwrap_or(&dir.path));
    std::fs::create_dir_all(&path)?;
    // Only set permissions if explicitly specified
    if dir.mode.is_some() {
      set_permissions(&path, dir.effective_mode())?;
    }
  }

  // 4. Systemd units (common)
  if let Some(systemd) = &pkg.common.systemd {
    let systemd_dir = pkgdir.join("lib/systemd/system");
    std::fs::create_dir_all(&systemd_dir)?;
    if let Some(content) = &systemd.service {
      std::fs::write(systemd_dir.join(format!("{}.service", pkg.common.pkgname)), content)?;
    }
    if let Some(content) = &systemd.socket {
      std::fs::write(systemd_dir.join(format!("{}.socket", pkg.common.pkgname)), content)?;
    }
    if let Some(content) = &systemd.timer {
      std::fs::write(systemd_dir.join(format!("{}.timer", pkg.common.pkgname)), content)?;
    }
    if let Some(content) = &systemd.user_service {
      let user_dir = pkgdir.join("usr/lib/systemd/user");
      std::fs::create_dir_all(&user_dir)?;
      std::fs::write(user_dir.join(format!("{}.service", pkg.common.pkgname)), content)?;
    }
    // Arch does not automatically enable; the PKGBUILD can call systemctl in post_install.
  }

  // 5. Shell completions (common)
  if let Some(comp) = &pkg.common.bash_completion {
    let dir = pkgdir.join("usr/share/bash-completion/completions");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(&pkg.common.pkgname), &comp.content)?;
  }
  if let Some(comp) = &pkg.common.zsh_completion {
    let dir = pkgdir.join("usr/share/zsh/vendor-completions");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(format!("_{}", pkg.common.pkgname)), &comp.content)?;
  }
  if let Some(comp) = &pkg.common.fish_completion {
    let dir = pkgdir.join("usr/share/fish/vendor_completions.d");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(format!("{}.fish", pkg.common.pkgname)), &comp.content)?;
  }

  // 6. Man pages (common)
  for man in &pkg.common.man_pages {
    let man_dir = pkgdir.join(format!("usr/share/man/man{}", man.section));
    std::fs::create_dir_all(&man_dir)?;
    let filename = format!("{}.{}", pkg.common.pkgname, man.section);
    std::fs::write(man_dir.join(filename), &man.content)?;
  }

  // 7. Desktop entry (common)
  if let Some(desktop) = &pkg.common.desktop {
    let apps_dir = pkgdir.join("usr/share/applications");
    std::fs::create_dir_all(&apps_dir)?;
    let desktop_content = desktop.generate();
    std::fs::write(apps_dir.join(pkg.common.desktop_file_name()), desktop_content)?;
  }

  // 8. Icons (common)
  for icon in &pkg.common.icons {
    let size_dir = icon.size.to_dir_name();
    let category_dir = icon.category.to_dir_name();
    let dest_dir = pkgdir.join(format!("usr/share/icons/hicolor/{}/{}", size_dir, category_dir));
    std::fs::create_dir_all(&dest_dir)?;
    // Ensure directory is world-readable and executable
    set_permissions(&dest_dir, 0o755)?;
    let icon_name = icon.source.file_name().unwrap().display().to_string();
    let dest_name = icon.dest_name.as_ref().unwrap_or_else(|| &icon_name);
    let dest_path = dest_dir.join(dest_name);
    std::fs::copy(&icon.source, &dest_path)?;
    // Ensure icon is world-readable
    set_permissions(&dest_path, 0o644)?;
  }

  // 9. tmpfiles.d (common)
  if let Some(tmpfiles) = &pkg.common.tmpfiles {
    let dir = pkgdir.join("usr/lib/tmpfiles.d");
    std::fs::create_dir_all(&dir)?;
    let content = tmpfiles.entries.join("\n");
    std::fs::write(dir.join(format!("{}.conf", pkg.common.pkgname)), content)?;
  }

  // 10. sysusers.d (common)
  if let Some(sysusers) = &pkg.common.sysusers {
    let dir = pkgdir.join("usr/lib/sysusers.d");
    std::fs::create_dir_all(&dir)?;
    let content = sysusers.entries.join("\n");
    std::fs::write(dir.join(format!("{}.conf", pkg.common.pkgname)), content)?;
  }

  // 11. Polkit actions (common)
  if let Some(polkit) = &pkg.common.polkit_action {
    let dir = pkgdir.join("usr/share/polkit-1/actions");
    std::fs::create_dir_all(&dir)?;
    let mut content = String::new();
    content.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    content.push_str("<!DOCTYPE policyconfig PUBLIC \"-//freedesktop//DTD PolicyKit Policy Configuration 1.0//EN\"\n");
    content.push_str(" \"http://www.freedesktop.org/standards/PolicyKit/1.0/policyconfig.dtd\">\n");
    content.push_str("<policyconfig>\n");
    content.push_str(&format!("  <action id=\"{}\">\n", polkit.action_id));
    content.push_str(&format!("    <description>{}</description>\n", polkit.description));
    if let Some(icon) = &polkit.icon {
      content.push_str(&format!("    <icon_name>{}</icon_name>\n", icon));
    }
    for default in &polkit.defaults {
      content.push_str(&format!("    <defaults><allow_{}/></defaults>\n", default));
    }
    content.push_str("  </action>\n");
    content.push_str("</policyconfig>\n");
    std::fs::write(dir.join(format!("{}.policy", pkg.common.pkgname)), content)?;
  }

  // 12. D-Bus services (common)
  if let Some(dbus) = &pkg.common.dbus_service {
    write_dbus_services(&pkgdir, dbus)?;
  }

  // 13. Documentation files (common)
  for doc in &pkg.common.doc_files {
    let dest_dir = pkgdir.join(format!("usr/share/doc/{}", pkg.common.pkgname));
    std::fs::create_dir_all(&dest_dir)?;
    let dest_name = doc.dest.file_name().unwrap_or_else(|| doc.source.file_name().unwrap());
    std::fs::copy(&doc.source, dest_dir.join(dest_name))?;
  }

  // 14. Metainfo / AppStream (common)
  if let Some(metainfo) = &pkg.common.metainfo {
    let dir = pkgdir.join("usr/share/metainfo");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(format!("{}.metainfo.xml", pkg.common.pkgname)), metainfo)?;
  }

  // 15. Write .MTREE from actual pkgdir contents (must be last, after all files are created)
  let mtree_content = generate_mtree_from_dir(&pkgdir)?;
  std::fs::write(pkgdir.join(".MTREE"), mtree_content)?;

  Ok(())
}

/// Build an Arch Linux package (.pkg.tar.zst).
/// Returns the path to the built package.
/// Uses pure Rust (tar + zstd) - no external makepkg dependency.
pub fn build_arch_package(pkg: &Package, source_dir: &str, out_dir: impl AsRef<std::path::Path>) -> std::io::Result<std::path::PathBuf> {
  let out_dir = out_dir.as_ref();
  std::fs::create_dir_all(out_dir)?;

  write_arch_package_tree(pkg, source_dir, out_dir)?;

  let pkg_name = &pkg.common.pkgname;
  let pkg_ver = pkg.common.pkgver.to_string();
  let pkg_rel = pkg.common.pkgrel;
  let arch = pkg.common.arch.first().map(|a| a.to_distro_string(DistroType::Arch)).unwrap_or_else(|| "any".to_string());

  let final_name = format!("{}-{}-{}-{}.pkg.tar.zst", pkg_name, pkg_ver, pkg_rel, arch);
  let final_path = out_dir.join(&final_name);

  // Calculate actual package size before tar creation
  let pkg_dir = out_dir.join("pkg");
  let pkg_size = calculate_dir_size(&pkg_dir);

  // Update PKGINFO with actual size
  let pkginfo_path = pkg_dir.join(".PKGINFO");
  let mut pkginfo_content = std::fs::read_to_string(&pkginfo_path).unwrap();
  pkginfo_content = pkginfo_content.lines()
    .map(|line| {
      if line.starts_with("size = ") {
        format!("size = {}", pkg_size)
      } else {
        line.to_string()
      }
    })
    .collect::<Vec<_>>()
    .join("\n");
  if !pkginfo_content.ends_with('\n') {
    pkginfo_content.push('\n');
  }
  std::fs::write(&pkginfo_path, pkginfo_content)?;

  // Also update MTREE with new PKGINFO size
  let mtree_path = pkg_dir.join(".MTREE");
  let mtree_content = generate_mtree_from_dir(&pkg_dir)?;
  std::fs::write(&mtree_path, mtree_content)?;

  // Create tar from pkg directory only
  let tar_content = create_pkg_tar(pkg, &pkg_dir)?;

  // Compress with zstd and write only the final package
  let compressed = zstd::encode_all(tar_content.as_slice(), 19)?;
  std::fs::write(&final_path, &compressed)?;

  // Clean up build artifacts
  let _ = std::fs::remove_file(out_dir.join("PKGBUILD"));
  let _ = std::fs::remove_dir_all(out_dir.join("pkg"));

  Ok(final_path)
}

fn calculate_dir_size(path: &Path) -> u64 {
  let mut size = 0u64;
  for entry in std::fs::read_dir(path).unwrap() {
    let entry = entry.unwrap();
    let metadata = entry.metadata().unwrap();
    if metadata.is_file() {
      size += metadata.len();
    } else if metadata.is_dir() {
      size += calculate_dir_size(&entry.path());
    }
  }
  size
}

fn create_pkg_tar(pkg: &Package, root: impl AsRef<Path>) -> std::io::Result<Vec<u8>> {
  use std::process::Command;

  let root = root.as_ref();

  // Create a list of all files (including metadata files at root)
  let mut files_list: Vec<String> = Vec::new();

  // Add metadata files first
  files_list.push(".PKGINFO".to_string());
  files_list.push(".BUILDINFO".to_string());
  files_list.push(".MTREE".to_string());

  // Add all other files from pkgdir
  collect_files(root, root, &mut files_list)?;

  // Write file list to a null-separated file
  let list_file = root.join(".filelist");
  let list_content = files_list.join("\0");
  std::fs::write(&list_file, list_content.as_bytes())?;

  // Create tar using bsdtar with null-separated file list, owned by root
  let output = Command::new("bsdtar")
    .current_dir(root)
    .args(["-cnf", "-", "--null", "--files-from=.filelist", "--owner=0", "--group=0"])
    .output()?;

  // Clean up list file
  let _ = std::fs::remove_file(&list_file);

  if !output.status.success() {
    let err = String::from_utf8_lossy(&output.stderr);
    return Err(std::io::Error::new(std::io::ErrorKind::Other, format!("tar failed: {}", err)));
  }
  Ok(output.stdout)
}

fn collect_files(root: &Path, current: &Path, files: &mut Vec<String>) -> std::io::Result<()> {
  for entry in std::fs::read_dir(current)? {
    let entry = entry?;
    let path = entry.path();
    let file_name = path.file_name().and_then(|n| n.to_str());

    // Skip metadata and temp files
    if file_name == Some(".filelist") || file_name == Some(".MTREE") || file_name == Some(".PKGINFO") || file_name == Some(".BUILDINFO") {
      continue;
    }

    let rel_path = path.strip_prefix(root).unwrap_or(&path);
    let rel_str = rel_path.display().to_string();

    if path.is_dir() {
      collect_files(root, &path, files)?;
    } else {
      files.push(rel_str);
    }
  }
  Ok(())
}

fn add_tree_to_tar<W: Write>(
  tar_builder: &mut TarBuilder<W>,
  root: impl AsRef<Path>,
  current: impl AsRef<Path>,
  prefix: &str,
) -> std::io::Result<()> {
  let root = root.as_ref();
  let current = current.as_ref();

  for entry in std::fs::read_dir(current)? {
    let entry = entry?;
    let path = entry.path();
    let relative = path.strip_prefix(root).unwrap_or(&path);
    let name = if prefix.is_empty() {
      relative.display().to_string()
    } else {
      format!("{}/{}", prefix, relative.display())
    };

    if path.is_dir() {
      let mut header = TarHeader::new_gnu();
      header.set_path(&name)?;
      header.set_mode(0o755);
      header.set_size(0);
      header.set_entry_type(tar::EntryType::Directory);
      tar_builder.append(&header, std::io::empty())?;
      add_tree_to_tar(tar_builder, root, &path, &name)?;
    } else {
      let mut header = TarHeader::new_gnu();
      header.set_path(&name)?;
      let metadata = entry.metadata()?;
      header.set_metadata(&metadata);
      tar_builder.append(&header, std::fs::File::open(&path)?)?;
    }
  }
  Ok(())
}

// const arch_tmp: &str = "";
// const deb_tmp: &str = "";
// const rmp_tmp: &str = "";

// #[derive(Default, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
// pub struct Version {
//   major: usize,
//   minor: usize,
//   patch: usize,
// }

// impl std::fmt::Display for Version {
//   fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{}.{}.{}", self.major, self.minor, self.patch) }
// }

// impl Version {
//   pub fn new(major: usize, minor: usize, patch: usize) -> Self { Self { major, minor, patch } }

//   fn str_to_usize(str: impl AsRef<str>) -> Result<usize, String> {
//     match usize::from_str_radix(str.as_ref().trim(), 10) {
//       Ok(v) => Ok(v),
//       Err(e) => Err(format!("Failed to convert string to usize, {e}")),
//     }
//   }

//   pub fn from_str(str: impl AsRef<str>) -> Result<Self, String> {
//     let str = str.as_ref().to_string();

//     if str.contains('.') {
//       let vec = str.split('.').collect::<Vec<&str>>();
//       if vec.len() == 3 {
//         let major = Self::str_to_usize(vec[0])?;
//         let minor = Self::str_to_usize(vec[1])?;
//         let patch = Self::str_to_usize(vec[2])?;
//         let version = Version::new(major, minor, patch);
//         // println!("{major}.{minor}.{patch}");
//         return Ok(version);
//       } else {
//         return Err(format!("wrong version {str}"));
//       }
//     } else {
//       return Err(String::from("Failed to parse version string"));
//     }
//   }
// }

// #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
// pub enum Architecture {
//   #[default]
//   // x86 family
//   I386, // Intel 80386 (32-bit)
//   I486,   // Intel 80486
//   I586,   // Pentium
//   I686,   // Pentium Pro/II/III/4 (32-bit)
//   X86X64, // AMD64/Intel 64 (64-bit)

//   // ARM family (32-bit)
//   Arm,    // Generic ARM
//   Armv4,  // ARMv4
//   Armv5,  // ARMv5
//   Armv6,  // ARMv6 (Raspberry Pi 1)
//   Armv7,  // ARMv7 (Raspberry Pi 2)
//   Armv7h, // ARMv7 hard-float
//   Armv7l, // ARMv7 little-endian

//   // ARM family (64-bit)
//   Arm64,   // AArch64 (ARMv8-A 64-bit)
//   Arm64v8, // ARMv8-A
//   Arm64v9, // ARMv9-A

//   // RISC-V
//   RiscV32, // RV32 (32-bit)
//   RiscV64, // RV64 (64-bit)

//   // PowerPC
//   Ppc,     // PowerPC (32-bit)
//   Ppc64,   // PowerPC 64-bit
//   Ppc64le, // PowerPC 64-bit little-endian

//   // MIPS
//   Mips,     // MIPS (32-bit big-endian)
//   Mipsel,   // MIPS (32-bit little-endian)
//   Mips64,   // MIPS 64-bit
//   Mips64el, // MIPS 64-bit little-endian

//   // IBM S/390
//   S390,  // 31-bit
//   S390X, // 64-bit

//   // Other architectures
//   Sparc,       // SPARC 32-bit
//   Sparc64,     // SPARC 64-bit
//   Alpha,       // DEC Alpha
//   Ia64,        // Intel Itanium
//   LoongArch64, // Loongson 64-bit

//   // Special
//   Any, // Architecture-independent (noarch)
//        // Unknown(String), // For custom/unknown architectures
// }

// impl std::fmt::Display for Architecture {
//   fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{}", self) }
// }

// impl Architecture {
//   /// Returns true if this architecture is 64-bit
//   pub fn is_64bit(&self) -> bool {
//     match self {
//       Architecture::X86X64 => true,
//       Architecture::Arm64 => true,
//       Architecture::Arm64v8 => true,
//       Architecture::Arm64v9 => true,
//       Architecture::RiscV64 => true,
//       Architecture::Ppc64 => true,
//       Architecture::Ppc64le => true,
//       Architecture::Mips64 => true,
//       Architecture::Mips64el => true,
//       Architecture::S390X => true,
//       Architecture::Sparc64 => true,
//       Architecture::Ia64 => true,
//       Architecture::LoongArch64 => true,
//       _ => false,
//     }
//   }

//   /// Returns the GOARCH string for Go cross-compilation
//   pub fn to_goarch(&self) -> &str {
//     match self {
//       Architecture::I386 | Architecture::I486 | Architecture::I586 | Architecture::I686 => "386",
//       Architecture::X86X64 => "amd64",
//       Architecture::Arm | Architecture::Armv4 | Architecture::Armv5 | Architecture::Armv6 | Architecture::Armv7 | Architecture::Armv7h | Architecture::Armv7l => "arm",
//       Architecture::Arm64 | Architecture::Arm64v8 | Architecture::Arm64v9 => "arm64",
//       Architecture::RiscV32 => "riscv32",
//       Architecture::RiscV64 => "riscv64",
//       Architecture::Ppc => "ppc",
//       Architecture::Ppc64 => "ppc64",
//       Architecture::Ppc64le => "ppc64le",
//       Architecture::Mips => "mips",
//       Architecture::Mipsel => "mipsle",
//       Architecture::Mips64 => "mips64",
//       Architecture::Mips64el => "mips64le",
//       Architecture::S390 => "s390",
//       Architecture::S390X => "s390x",
//       Architecture::Sparc => "sparc",
//       Architecture::Sparc64 => "sparc64",
//       Architecture::Alpha => "alpha",
//       Architecture::Ia64 => "ia64",
//       Architecture::LoongArch64 => "loong64",
//       Architecture::Any => "any",
//     }
//   }

//   /// Returns the Rust target triple for this architecture
//   pub fn to_rust_target(&self) -> &str {
//     match self {
//       Architecture::I686 => "i686-unknown-linux-gnu",
//       Architecture::X86X64 => "x86_64-unknown-linux-gnu",
//       Architecture::Armv7 => "armv7-unknown-linux-gnueabihf",
//       Architecture::Arm64 => "aarch64-unknown-linux-gnu",
//       Architecture::RiscV64 => "riscv64gc-unknown-linux-gnu",
//       Architecture::Ppc64le => "powerpc64le-unknown-linux-gnu",
//       Architecture::S390X => "s390x-unknown-linux-gnu",
//       _ => "unknown-unknown-linux-gnu",
//     }
//   }
// }

// #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
// pub enum Licence {
//   #[default]
//   // GNU Licenses
//   GPL, // Generic GPL (version unspecified)
//   GPL1,     // GPL version 1
//   GPL2,     // GPL version 2
//   GPL3,     // GPL version 3
//   GPL1Plus, // GPLv1 or later
//   GPL2Plus, // GPLv2 or later
//   GPL3Plus, // GPLv3 or later

//   LGPL,        // Generic LGPL
//   LGPL2,       // LGPL version 2
//   LGPL2_1,     // LGPL version 2.1
//   LGPL3,       // LGPL version 3
//   LGPL2Plus,   // LGPLv2 or later
//   LGPL2_1Plus, // LGPLv2.1 or later
//   LGPL3Plus,   // LGPLv3 or later

//   AGPL,      // GNU Affero GPL
//   AGPL3,     // AGPL version 3
//   AGPL3Plus, // AGPLv3 or later

//   GFDL,    // GNU Free Documentation License
//   GFDL1_1, // GFDL 1.1
//   GFDL1_2, // GFDL 1.2
//   GFDL1_3, // GFDL 1.3

//   // BSD Licenses
//   BSD,     // Generic BSD (2-clause)
//   BSD2,    // BSD 2-Clause (Simplified)
//   BSD3,    // BSD 3-Clause (Revised)
//   BSD4,    // BSD 4-Clause (Original)
//   BSDZero, // BSD Zero-Clause

//   // MIT/X11
//   MIT,  // MIT License
//   MIT0, // MIT No Attribution
//   X11,  // X11 License

//   // Apache
//   Apache1,   // Apache License 1.0
//   Apache1_1, // Apache License 1.1
//   Apache2,   // Apache License 2.0

//   // MPL
//   MPL1,   // Mozilla Public License 1.0
//   MPL1_1, // Mozilla Public License 1.1
//   MPL2,   // Mozilla Public License 2.0

//   // Creative Commons
//   CC0,         // CC0 1.0 Universal
//   CC_BY,       // CC Attribution
//   CC_BY_SA,    // CC Attribution-ShareAlike
//   CC_BY_ND,    // CC Attribution-NoDerivs
//   CC_BY_NC,    // CC Attribution-NonCommercial
//   CC_BY_NC_SA, // CC Attribution-NonCommercial-ShareAlike
//   CC_BY_NC_ND, // CC Attribution-NonCommercial-NoDerivs

//   // Other Open Source
//   Artistic,  // Artistic License
//   Artistic2, // Artistic License 2.0
//   ISC,       // ISC License
//   Zlib,      // Zlib/libpng License
//   ZPL,       // Zope Public License
//   Python,    // Python Software Foundation License
//   Ruby,      // Ruby License
//   Perl,      // Perl Artistic License
//   PHP3,      // PHP License 3.0
//   PHP3_01,   // PHP License 3.01
//   WTFPL,     // Do What The Fuck You Want To Public License
//   Unlicense, // The Unlicense

//   // Commercial/Proprietary
//   Commercial,  // Commercial license
//   Proprietary, // Proprietary (all rights reserved)
//   Shareware,   // Shareware
//   Freeware,    // Freeware (but not open source)
//   Demo,        // Demo version

//   // Public Domain
//   PublicDomain, // Public domain

//   // Other Common
//   OpenSSL,   // OpenSSL License
//   Sleepycat, // Sleepycat License (Berkeley DB)
//   Boost,     // Boost Software License
//   Eclipse,   // Eclipse Public License
//   EPL1,      // Eclipse Public License 1.0
//   EPL2,      // Eclipse Public License 2.0
//   CDDL,      // Common Development and Distribution License
//   CDDL1,     // CDDL 1.0
//   CDDL1_1,   // CDDL 1.1

//   // Custom/Unknown
//   // Custom(String), // Custom license text or identifier
//   Unknown, // Unknown license
// }

// impl std::fmt::Display for Licence {
//   fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{}", self) }
// }

// #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
// pub enum BuildOption {
//   Strip,     // strip symbols
//   Docs,      // compress docs
//   Libtool,   // fix libtool files
//   Zipman,    // compress man pages
//   NoExtract, // don't extract source
//   #[default]
//   NoBuild, // skip build
//   NoCheck,   // skip check
//   NoDebug,   // skip debug splitting
// }

// impl std::fmt::Display for BuildOption {
//   fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{}", self) }
// }

// #[derive(Debug, Clone, PartialEq, Eq)]
// pub enum BuildFlag {
//   /// Strip symbols from binaries and libraries
//   Strip,
//   /// Compress manual pages with gzip
//   Zipman,
//   /// Purge files in /usr/lib/systemd/system
//   Purge,
//   /// Remove static library files
//   Staticlibs,
//   /// Remove libtool .la files
//   Libtool,
//   /// Compress debug sections with debugedit
//   Debug,
//   /// Extract all source files (default)
//   Extract,
//   /// Run the build() function
//   Build,
//   /// Run the check() function
//   Check,
//   /// Run the package() function
//   Package,
//   /// Split debug symbols into separate packages
//   SplitDebug,
// }

// impl BuildFlag {
//   /// Parse from makepkg.conf format (e.g., "!strip" or "strip")
//   pub fn from_str(s: &str) -> Option<Self> {
//     match s.trim_matches('!') {
//       "strip" => Some(Self::Strip),
//       "zipman" => Some(Self::Zipman),
//       "purge" => Some(Self::Purge),
//       "staticlibs" => Some(Self::Staticlibs),
//       "libtool" => Some(Self::Libtool),
//       "debug" => Some(Self::Debug),
//       "extract" => Some(Self::Extract),
//       "build" => Some(Self::Build),
//       "check" => Some(Self::Check),
//       "package" => Some(Self::Package),
//       "splitdebug" => Some(Self::SplitDebug),
//       _ => None,
//     }
//   }

//   /// Returns true if this flag is disabled by default (prefixed with !)
//   pub fn default_enabled(&self) -> bool {
//     match self {
//       Self::Strip => true,
//       Self::Zipman => true,
//       Self::Purge => false,
//       Self::Staticlibs => false,
//       Self::Libtool => true,
//       Self::Debug => false,
//       Self::Extract => true,
//       Self::Build => true,
//       Self::Check => true,
//       Self::Package => true,
//       Self::SplitDebug => false,
//     }
//   }
// }

// #[derive(Debug, Clone, PartialEq, Eq)]
// pub enum BuildEnv {
//   /// Use ccache for faster recompilation
//   Ccache,
//   /// Use distcc for distributed compilation
//   Distcc,
//   /// Enable colorized output
//   Color,
//   /// Enable compiler output during build
//   BuildDocs,
//   /// Enable fakeroot for package building
//   Fakeroot,
//   /// Enable integrity checking of source files
//   CheckIntegrity,
//   /// Run check() function during build
//   RunCheck,
//   /// Run prepare() function
//   RunPrepare,
//   /// Sign packages with GPG
//   SignPackages,
// }

// impl BuildEnv {
//   /// Parse from makepkg.conf format (e.g., "!distcc" or "distcc")
//   pub fn from_str(s: &str) -> Option<Self> {
//     match s.trim_matches('!') {
//       "ccache" => Some(Self::Ccache),
//       "distcc" => Some(Self::Distcc),
//       "color" => Some(Self::Color),
//       "builddocs" => Some(Self::BuildDocs),
//       "fakeroot" => Some(Self::Fakeroot),
//       "check_integrity" => Some(Self::CheckIntegrity),
//       "run_check" => Some(Self::RunCheck),
//       "run_prepare" => Some(Self::RunPrepare),
//       "sign_packages" => Some(Self::SignPackages),
//       _ => None,
//     }
//   }

//   /// Returns true if this env flag is enabled by default (prefixed with !)
//   pub fn default_enabled(&self) -> bool {
//     match self {
//       Self::Ccache => false,
//       Self::Distcc => false,
//       Self::Color => true,
//       Self::BuildDocs => true,
//       Self::Fakeroot => true,
//       Self::CheckIntegrity => true,
//       Self::RunCheck => true,
//       Self::RunPrepare => true,
//       Self::SignPackages => false,
//     }
//   }
// }

// #[derive(Clone, Debug, Default)]
// pub struct PKGInfo {
//   pub maintainer: Vec<String>,
//   // Basic metadata
//   pub pkgname: String, // or Vec<String> for split packages
//   pub pkgver: String,  // Version as string (handles complex cases)
//   pub pkgrel: usize,
//   pub epoch: Option<usize>,
//   pub pkgdesc: Option<String>,
//   pub arch: Vec<Architecture>, // Usually ["i686", "x86_64", "any"]
//   pub url: Option<String>,
//   pub license: Vec<String>, // Multiple licenses possible

//   // Dependencies
//   pub depends: Vec<String>,
//   pub makedepends: Vec<String>,
//   pub checkdepends: Vec<String>,
//   pub optdepends: Vec<String>, // Often includes descriptions: "package: description"

//   // Package relationships
//   pub provides: Vec<String>,
//   pub conflicts: Vec<String>,
//   pub replaces: Vec<String>,

//   // Installation & build
//   pub install: Option<String>,   // .install script filename
//   pub changelog: Option<String>, // .changelog filename

//   // Source files
//   pub source: Vec<String>,
//   pub noextract: Vec<String>,

//   // Checksums (support multiple algorithms)
//   pub sha256sums: Vec<String>, // Can be Vec<Option<String>> for "SKIP"
//   pub sha512sums: Option<Vec<String>>,
//   // ... other hash types: md5sums, sha1sums, etc.

//   // Build control
//   pub groups: Vec<String>,
//   pub backup: Vec<String>,
//   pub options: Vec<BuildOption>, // Use enum rather than Vec<String>
//   pub validpgpkeys: Vec<String>,

//   // Split package support
//   pub pkgbase: Option<String>, // For split packages

//   // Functions (represented as strings or enums)
//   pub prepare: Option<String>, // Would contain shell script
//   pub build: Option<String>,
//   pub check: Option<String>,
//   pub package: Option<String>,

//   // Build system integration
//   pub uses_default_makepkg_conf: Option<bool>,
//   pub carch: Option<String>,
//   pub chost: Option<String>,
//   pub cflags: Option<String>,
//   pub cxxflags: Option<String>,
//   pub ldflags: Option<String>,
//   pub debug_cflags: Option<String>,
//   pub debug_cxxflags: Option<String>,
//   pub debug_ldflags: Option<String>,
//   pub buildenv: Vec<BuildEnv>,    // like !distcc, ccache, etc.
//   pub buildflags: Vec<BuildFlag>, // like !strip, !zipman, etc.

//   // Special handling
//   pub force_ver: Option<String>, // For VCS packages
//   pub no_pch: Option<bool>,
//   pub strip_binaries: Option<bool>,
//   // Maintainer: String,
//   // pkgname: String,
//   // pkgver: Version,
//   // pkgrel: usize,
//   // epoch: usize,
//   // pkgdesc: String,
//   // arch: Architecture,
//   // url: String,
//   // license: Licence,
//   // groups: Vec<String>,
//   // depends: Vec<String>,
//   // makedepends: Vec<String>,
//   // checkdepends: Vec<String>,
//   // optdepends: Vec<String>,
//   // provides: Vec<String>,
//   // conflicts: Vec<String>,
//   // replaces: Vec<String>,
//   // backup: Vec<String>,
//   // options: Vec<String>,
//   // install: bool, //????
//   // changelog: String,
//   // source: Vec<String>,
//   // noextract: Vec<String>,
//   // sha256sums: Vec<String>,
//   // validpgpkeys: Vec<String>,
// }
// impl PKGInfo {
//   pub fn new(
//     maintainer: Vec<String>, pkgname: String, pkgver: String, pkgrel: usize, epoch: Option<usize>, pkgdesc: Option<String>, arch: Vec<Architecture>, url: Option<String>, license: Vec<String>, depends: Vec<String>, makedepends: Vec<String>, checkdepends: Vec<String>, optdepends: Vec<String>, provides: Vec<String>, conflicts: Vec<String>, replaces: Vec<String>, install: Option<String>, changelog: Option<String>, source: Vec<String>, noextract: Vec<String>, sha256sums: Vec<String>,
//     sha512sums: Option<Vec<String>>, groups: Vec<String>, backup: Vec<String>, options: Vec<BuildOption>, validpgpkeys: Vec<String>, pkgbase: Option<String>, prepare: Option<String>, build: Option<String>, check: Option<String>, package: Option<String>, uses_default_makepkg_conf: Option<bool>, carch: Option<String>, chost: Option<String>, cflags: Option<String>, cxxflags: Option<String>, ldflags: Option<String>, debug_cflags: Option<String>, debug_cxxflags: Option<String>,
//     debug_ldflags: Option<String>, buildenv: Vec<BuildEnv>, buildflags: Vec<BuildFlag>, force_ver: Option<String>, no_pch: Option<bool>, strip_binaries: Option<bool>,
//   ) -> Self {
//     return Self {
//       maintainer: todo!(),
//       pkgname: todo!(),
//       pkgver: todo!(),
//       pkgrel: todo!(),
//       epoch: todo!(),
//       pkgdesc: todo!(),
//       arch: todo!(),
//       url: todo!(),
//       license: todo!(),
//       depends: todo!(),
//       makedepends: todo!(),
//       checkdepends: todo!(),
//       optdepends: todo!(),
//       provides: todo!(),
//       conflicts: todo!(),
//       replaces: todo!(),
//       install: todo!(),
//       changelog: todo!(),
//       source: todo!(),
//       noextract: todo!(),
//       sha256sums: todo!(),
//       sha512sums: todo!(),
//       groups: todo!(),
//       backup: todo!(),
//       options: todo!(),
//       validpgpkeys: todo!(),
//       pkgbase: todo!(),
//       prepare: todo!(),
//       build: todo!(),
//       check: todo!(),
//       package: todo!(),
//       uses_default_makepkg_conf: todo!(),
//       carch: todo!(),
//       chost: todo!(),
//       cflags: todo!(),
//       cxxflags: todo!(),
//       ldflags: todo!(),
//       debug_cflags: todo!(),
//       debug_cxxflags: todo!(),
//       debug_ldflags: todo!(),
//       buildenv: todo!(),
//       buildflags: todo!(),
//       force_ver: todo!(),
//       no_pch: todo!(),
//       strip_binaries: todo!(),
//     };
//   }
// }

// fn get_project_info(pkg_info_path: impl AsRef<std::path::Path>) {
//   let pkg_info_path = pkg_info_path.as_ref();
//   let info = PKGInfo::default();
// }
