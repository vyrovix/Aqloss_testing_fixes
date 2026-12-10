use anyhow::{bail, Context, Result};
use base64::engine::general_purpose::URL_SAFE;
use base64::Engine;
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum FlutterBuildMode {
    Debug,
    Release,
}

impl FlutterBuildMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Release => "release",
        }
    }
}

fn ensure_success(status: std::process::ExitStatus, program: &OsStr) -> Result<()> {
    if !status.success() {
        bail!(
            "{} exited with status {}",
            program.to_string_lossy(),
            status
        );
    }
    Ok(())
}

fn run(program: &Path, args: &[String], cwd: &Path) -> Result<()> {
    println!(
        "  running: {} {}",
        program.display(),
        args.join(" ")
    );
    let status = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .status()
        .with_context(|| format!("could not start {}", program.display()))?;
    ensure_success(status, program.as_os_str())
}

fn find_flutter(project_root: &Path) -> Result<PathBuf> {
    if let Some(root) = env::var_os("FLUTTER_ROOT").map(PathBuf::from) {
        let candidate = root.join("bin/flutter");
        if candidate.is_file() {
            return Ok(candidate.canonicalize().unwrap_or(candidate));
        }
    }

    // Common local layout: Project/VF-Aqloss and Project/Flutter.
    if let Some(parent) = project_root.parent() {
        let sibling_sdk = parent.join("Flutter/bin/flutter");
        if sibling_sdk.is_file() {
            return Ok(sibling_sdk.canonicalize().unwrap_or(sibling_sdk));
        }
    }

    let path = env::var_os("PATH").context("PATH is not set")?;
    for directory in env::split_paths(&path) {
        let candidate = directory.join("flutter");
        if candidate.is_file() {
            return Ok(candidate.canonicalize().unwrap_or(candidate));
        }
    }
    bail!("Flutter not found. Install it in ../Flutter, add it to PATH, or set FLUTTER_ROOT")
}

fn find_named(
    root: &Path,
    name: &str,
    preferred_mode: FlutterBuildMode,
    allow_other_mode_fallback: bool,
) -> Result<PathBuf> {
    let mut matches = Vec::new();
    let mut pending = vec![root.to_path_buf()];

    while let Some(directory) = pending.pop() {
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(_) => continue,
        };

        for entry in entries.flatten() {
            let path = entry.path();
            let file_type = match entry.file_type() {
                Ok(file_type) => file_type,
                Err(_) => continue,
            };
            if file_type.is_dir() {
                pending.push(path);
            } else if path.file_name() == Some(OsStr::new(name)) {
                matches.push(path);
            }
        }
    }

    matches.sort_by_key(|path| {
        let text = path
            .strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .to_ascii_lowercase();
        let preferred = text.contains(preferred_mode.as_str());
        let other_mode = match preferred_mode {
            FlutterBuildMode::Debug => text.contains("release") || text.contains("profile"),
            FlutterBuildMode::Release => text.contains("debug") || text.contains("profile"),
        };
        let linux_x64 = text.contains("linux-x64");
        (
            if preferred {
                0
            } else if other_mode {
                2
            } else {
                1
            },
            if linux_x64 { 0 } else { 1 },
            text,
        )
    });

    let selected = matches.into_iter().next().with_context(|| {
        format!(
            concat!(
                "{} for Flutter {} mode was not found below {}; ",
                "run `flutter precache --linux` and retry"
            ),
            name,
            preferred_mode.as_str(),
            root.display()
        )
    })?;
    let relative = selected
        .strip_prefix(root)
        .unwrap_or(&selected)
        .to_string_lossy()
        .to_ascii_lowercase();
    let is_other_mode = match preferred_mode {
        FlutterBuildMode::Debug => relative.contains("release") || relative.contains("profile"),
        FlutterBuildMode::Release => relative.contains("debug") || relative.contains("profile"),
    };
    if is_other_mode && !allow_other_mode_fallback {
        bail!(
            "found {name} for the wrong Flutter build mode at {}; requested {} mode",
            selected.display(),
            preferred_mode.as_str()
        );
    }
    Ok(selected)
}

fn copy_dir(source: &Path, destination: &Path) -> Result<()> {
    if destination.exists() {
        fs::remove_dir_all(destination)
            .with_context(|| format!("cannot replace {}", destination.display()))?;
    }
    fs::create_dir_all(destination)?;

    for entry in
        fs::read_dir(source).with_context(|| format!("cannot read {}", source.display()))?
    {
        let entry = entry?;
        let source_path = entry.path();
        let destination_path = destination.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&source_path, &destination_path)?;
        } else {
            fs::copy(&source_path, &destination_path).with_context(|| {
                format!(
                    "cannot copy {} to {}",
                    source_path.display(),
                    destination_path.display()
                )
            })?;
        }
    }
    Ok(())
}

fn copy_file(source: &Path, destination: &Path) -> Result<()> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(source, destination).with_context(|| {
        format!(
            "cannot copy {} to {}",
            source.display(),
            destination.display()
        )
    })?;
    Ok(())
}

fn flutter_mode_for_profile(root: &Path, profile: &str) -> Result<FlutterBuildMode> {
    let manifest_path = root.join("Cargo.toml");
    let manifest_text = fs::read_to_string(&manifest_path)
        .with_context(|| format!("cannot read {}", manifest_path.display()))?;
    let manifest: toml::Value = toml::from_str(&manifest_text)
        .with_context(|| format!("cannot parse {}", manifest_path.display()))?;
    resolve_flutter_mode(profile, &manifest, &mut Vec::new())
}

fn resolve_flutter_mode(
    profile: &str,
    manifest: &toml::Value,
    visited: &mut Vec<String>,
) -> Result<FlutterBuildMode> {
    match profile {
        "dev" | "debug" | "test" => return Ok(FlutterBuildMode::Debug),
        "release" | "bench" => return Ok(FlutterBuildMode::Release),
        _ => {}
    }

    if visited.iter().any(|visited_profile| visited_profile == profile) {
        bail!(
            "Cargo profile inheritance cycle detected: {} -> {profile}",
            visited.join(" -> ")
        );
    }

    let profile_definition = manifest
        .get("profile")
        .and_then(toml::Value::as_table)
        .and_then(|profiles| profiles.get(profile))
        .and_then(toml::Value::as_table)
        .with_context(|| {
            format!(
                concat!(
                    "Cargo profile `{}` is not defined in Cargo.toml; define it ",
                    "with an `inherits = \"dev\"` or `inherits = \"release\"` setting"
                ),
                profile
            )
        })?;
    let inherited_profile = profile_definition
        .get("inherits")
        .and_then(toml::Value::as_str)
        .with_context(|| {
            format!("Cargo profile `{profile}` must specify which profile it inherits from")
        })?;

    visited.push(profile.to_owned());
    let mode = resolve_flutter_mode(inherited_profile, manifest, visited);
    visited.pop();
    mode
}

fn target_profile_directory(out_dir: &Path) -> Result<PathBuf> {
    // Cargo places build-script output at:
    // target/<target-triple?>/<profile>/build/<package>/<hash>/out
    // Find Cargo's `build` directory instead of relying on a fixed number of
    // parent components, since the optional target triple changes the depth.
    out_dir
        .ancestors()
        .find(|ancestor| ancestor.file_name() == Some(OsStr::new("build")))
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .with_context(|| {
            format!(
                "cannot determine Cargo profile directory from build-script output directory {}",
                out_dir.display()
            )
        })
}

fn build_flutter(root: &Path, out_dir: &Path, profile: &str) -> Result<()> {
    let flutter_mode = flutter_mode_for_profile(root, profile)?;
    println!(
        "cargo:warning=Building Flutter {} assets for Cargo profile `{profile}`",
        flutter_mode.as_str()
    );

    let flutter = find_flutter(root)?;
    let flutter_root = env::var_os("FLUTTER_ROOT")
        .map(PathBuf::from)
        .filter(|root| root.join("bin/flutter").is_file())
        .or_else(|| flutter.parent().and_then(Path::parent).map(Path::to_path_buf))
        .context("could not determine Flutter SDK root; set FLUTTER_ROOT")?;

    run(&flutter, &["pub".into(), "get".into()], root)?;
    run(
        &flutter,
        &["precache".into(), "--linux".into()],
        root,
    )?;

    let flutter_output = out_dir.join(format!("flutter-{}", flutter_mode.as_str()));
    if flutter_output.exists() {
        fs::remove_dir_all(&flutter_output)?;
    }
    fs::create_dir_all(&flutter_output)?;

    let output_arg = format!("--output={}", flutter_output.display());
    let dart_defines_arg = env::var("AQLOSS_CHANNEL").ok().map(|channel| {
        let define = format!("AQLOSS_CHANNEL={channel}");
        format!(
            "-dDartDefines={}",
            URL_SAFE.encode(define.as_bytes())
        )
    });
    let is_debug = flutter_mode == FlutterBuildMode::Debug;
    let tree_shake_icons_arg = format!("-dTreeShakeIcons={}", !is_debug);
    let track_widget_creation_arg = format!("-dTrackWidgetCreation={is_debug}");
    let build_mode_arg = format!("-dBuildMode={}", flutter_mode.as_str());
    let assemble_target = format!("{}_bundle_linux-x64_assets", flutter_mode.as_str());

    let mut assemble_args = vec![
        "assemble".to_owned(),
        output_arg,
        "-dTargetPlatform=linux-x64".to_owned(),
        "-dTargetFile=lib/main.dart".to_owned(),
        build_mode_arg,
        tree_shake_icons_arg,
        "-dDartObfuscation=false".to_owned(),
        track_widget_creation_arg,
    ];
    if let Some(define) = dart_defines_arg {
        assemble_args.push(define);
    }
    assemble_args.push(assemble_target);
    run(&flutter, &assemble_args, root)?;

    let engine_artifacts = flutter_root.join("bin/cache/artifacts/engine");
    let engine = find_named(
        &engine_artifacts,
        "libflutter_linux_gtk.so",
        flutter_mode,
        false,
    )?;
    let icu_data = find_named(&engine_artifacts, "icudtl.dat", flutter_mode, true)?;
    let flutter_assets = flutter_output.join("flutter_assets");
    let app_library = flutter_output.join("lib/libapp.so");

    if !flutter_assets.is_dir() {
        bail!(
            "Flutter {} bundle is missing {}; the assets target did not complete",
            flutter_mode.as_str(),
            flutter_assets.display()
        );
    }
    if is_debug {
        let kernel_blob = flutter_assets.join("kernel_blob.bin");
        if !kernel_blob.is_file() {
            bail!(
                concat!(
                    "Flutter debug bundle is missing {}; the debug JIT bundle was not ",
                    "assembled correctly"
                ),
                kernel_blob.display()
            );
        }
    } else if !app_library.is_file() {
        bail!(
            concat!(
                "Flutter release bundle is missing {}; the release AOT bundle was not ",
                "assembled correctly"
            ),
            app_library.display()
        );
    }

    let profile_dir = target_profile_directory(out_dir)?;
    let data_dir = profile_dir.join("data");
    let library_dir = profile_dir.join("lib");
    fs::create_dir_all(&data_dir)?;
    fs::create_dir_all(&library_dir)?;

    copy_file(&engine, &library_dir.join("libflutter_linux_gtk.so"))?;
    copy_file(&icu_data, &data_dir.join("icudtl.dat"))?;
    copy_dir(&flutter_assets, &data_dir.join("flutter_assets"))?;

    let bundled_app_library = library_dir.join("libapp.so");
    if app_library.is_file() {
        copy_file(&app_library, &bundled_app_library)?;
    } else if bundled_app_library.exists() {
        fs::remove_file(bundled_app_library)?;
    }

    println!(
        "cargo:warning=Flutter runtime staged beside the Rust executable at {}",
        profile_dir.display()
    );
    Ok(())
}

fn main() -> Result<()> {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=pubspec.yaml");
    println!("cargo:rerun-if-changed=pubspec.lock");
    println!("cargo:rerun-if-changed=analysis_options.yaml");
    println!("cargo:rerun-if-changed=lib");
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=shaders");
    println!("cargo:rerun-if-env-changed=PATH");
    println!("cargo:rerun-if-env-changed=FLUTTER_ROOT");
    println!("cargo:rerun-if-env-changed=AQLOSS_CHANNEL");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "linux" {
        bail!("Aqloss currently builds its Flutter desktop host for Linux only");
    }

    let root = PathBuf::from(
        env::var_os("CARGO_MANIFEST_DIR").context("CARGO_MANIFEST_DIR is missing")?,
    );
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").context("OUT_DIR is missing")?);
    let profile_dir = target_profile_directory(&out_dir)?;
    let profile = profile_dir
        .file_name()
        .and_then(OsStr::to_str)
        .context("could not determine the Cargo profile name")?;
    build_flutter(&root, &out_dir, profile)
}
