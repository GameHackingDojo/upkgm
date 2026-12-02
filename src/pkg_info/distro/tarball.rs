use crate::pkg_info::common::{Architecture, DistroType, Package};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TarballConfig {
  pub enabled: bool,
}

fn append_tree<W: Write>(builder: &mut tar::Builder<W>, root: &Path, dir: &Path) -> std::io::Result<()> {
  let mut entries = std::fs::read_dir(dir)?.collect::<Result<Vec<_>, _>>()?;
  entries.sort_by_key(|entry| entry.file_name());
  for entry in entries {
    if entry.file_name().to_string_lossy().starts_with('.') {
      continue;
    }
    let path = entry.path();
    let rel = path.strip_prefix(root).unwrap_or(&path);
    if path.is_dir() {
      builder.append_dir(rel, &path)?;
      append_tree(builder, root, &path)?;
    } else {
      builder.append_path_with_name(&path, rel)?;
    }
  }
  Ok(())
}

pub fn build_tarball(pkg: &Package, source_dir: &str, out_dir: impl AsRef<Path>) -> std::io::Result<PathBuf> {
  let out_dir = out_dir.as_ref();
  std::fs::create_dir_all(out_dir)?;

  let staging = tempfile::tempdir()?;
  crate::pkg_info::distro::arch::write_arch_package_tree(pkg, source_dir, staging.path())?;
  let root = staging.path().join("pkg");

  let arch = pkg.common.arch.first().unwrap_or(&Architecture::X86x64).to_distro_string(DistroType::Arch);
  let output = out_dir.join(format!("{}-{}-{}.tar.gz", pkg.common.pkgname, pkg.common.pkgver, arch));

  let file = std::fs::File::create(&output)?;
  let encoder = flate2::GzBuilder::new().write(file, flate2::Compression::best());
  let mut builder = tar::Builder::new(encoder);
  builder.mode(tar::HeaderMode::Deterministic);
  append_tree(&mut builder, &root, &root)?;
  let encoder = builder.into_inner()?;
  encoder.finish()?.sync_all()?;

  Ok(output)
}
