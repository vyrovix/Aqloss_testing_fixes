use anyhow::{bail, Context, Result};
use base64::Engine;
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

const APP_BINARY: &str = "Aqloss";
const APP_ID: &str = "xyz.nokarin.aqloss";

fn run(program: &OsStr, args: &[&OsStr], cwd: &Path) -> Result<()> {
    println!(
        "+ {} {}",
        program.to_string_lossy(),
        args.iter()
            .map(|a| a.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" ")
    );
    let status = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .status()
        .with_context(|| format!("could not start {}", program.to_string_lossy()))?;
    ensure_success(status, program)
}

fn ensure_success(status: ExitStatus, program: &OsStr) -> Result<()> {
    if !status.success() {
        bail!(
            "{} exited with status {}",
            program.to_string_lossy(),
            status
        );
    }
    Ok(())
}

fn find_on_path(name: &str) -> Result<PathBuf> {
    let path = env::var_os("PATH").context("PATH is not set")?;
    for directory in env::split_paths(&path) {
        let candidate = directory.join(name);
        if candidate.is_file() {
            return Ok(candidate.canonicalize().unwrap_or(candidate));
        }
    }
    bail!("{name} was not found on PATH")
}

fn find_named(root: &Path, name: &str, prefer_release: bool) -> Result<PathBuf> {
    let mut matches = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.file_name() == Some(OsStr::new(name)) {
                matches.push(path);
            }
        }
    }
    matches.sort_by_key(|path| {
        let text = path.to_string_lossy().to_ascii_lowercase();
        let release = text.contains("release");
        let linux_x64 = text.contains("linux-x64");
        (
            if prefer_release == release { 0 } else { 1 },
            if linux_x64 { 0 } else { 1 },
            text,
        )
    });
    matches.into_iter().next().with_context(|| {
        format!(
            "{name} was not found below {}. Run `flutter precache --linux` and retry",
            root.display()
        )
    })
}

fn copy_dir(source: &Path, destination: &Path) -> Result<()> {
    fs::create_dir_all(destination)?;
    for entry in
        fs::read_dir(source).with_context(|| format!("cannot read {}", source.display()))?
    {
        let entry = entry?;
        let source_path = entry.path();
        let destination_path = destination.join(entry.file_name());
        if source_path.is_dir() {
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

fn cargo_target_dir(root: &Path) -> PathBuf {
    match env::var_os("CARGO_TARGET_DIR").map(PathBuf::from) {
        Some(path) if path.is_absolute() => path,
        Some(path) => root.join(path),
        None => root.join("target"),
    }
}

fn project_root() -> Result<PathBuf> {
    let current = env::current_dir().context("cannot determine current directory")?;
    current
        .ancestors()
        .find(|path| {
            path.join("Cargo.toml").is_file()
                && path.join("pubspec.yaml").is_file()
                && path.join("tools/aqloss-build/Cargo.toml").is_file()
        })
        .map(Path::to_path_buf)
        .context("could not find the Aqloss repository root; run Cargo from inside the repository")
}

fn build(root: &Path) -> Result<PathBuf> {
    if !cfg!(target_os = "linux") {
        bail!("Aqloss is currently configured for Linux builds only");
    }

    let flutter = find_on_path("flutter")?;
    let cargo = find_on_path("cargo")?;
    let flutter_root = env::var_os("FLUTTER_ROOT")
        .map(PathBuf::from)
        .or_else(|| {
            flutter
                .parent()
                .and_then(Path::parent)
                .map(Path::to_path_buf)
        })
        .context("could not determine Flutter SDK root; set FLUTTER_ROOT")?;

    run(
        flutter.as_os_str(),
        &[OsStr::new("pub"), OsStr::new("get")],
        root,
    )?;
    run(
        flutter.as_os_str(),
        &[OsStr::new("precache"), OsStr::new("--linux")],
        root,
    )?;

    let workspace_manifest = root.join("Cargo.toml");
    run(
        cargo.as_os_str(),
        &[
            OsStr::new("build"),
            OsStr::new("--profile"),
            OsStr::new("fullnative"),
            OsStr::new("--manifest-path"),
            workspace_manifest.as_os_str(),
            OsStr::new("--package"),
            OsStr::new("aqloss_rust_core"),
            OsStr::new("--package"),
            OsStr::new("aqloss-linux-runner"),
        ],
        root,
    )?;

    let flutter_output = root.join("build/aqloss_flutter/release");
    if flutter_output.exists() {
        fs::remove_dir_all(&flutter_output)?;
    }
    fs::create_dir_all(&flutter_output)?;
    let output_arg = format!("--output={}", flutter_output.display());
    let dart_defines_arg = env::var("AQLOSS_CHANNEL").ok().map(|channel| {
        let define = format!("AQLOSS_CHANNEL={channel}");
        format!(
            "-dDartDefines={}",
            base64::engine::general_purpose::URL_SAFE.encode(define)
        )
    });
    let mut assemble_args = vec![
        OsStr::new("assemble"),
        OsStr::new(output_arg.as_str()),
        OsStr::new("-dTargetPlatform=linux-x64"),
        OsStr::new("-dTargetFile=lib/main.dart"),
        OsStr::new("-dBuildMode=release"),
        OsStr::new("-dTreeShakeIcons=true"),
        OsStr::new("-dDartObfuscation=false"),
        OsStr::new("-dTrackWidgetCreation=false"),
    ];
    if let Some(define) = dart_defines_arg.as_deref() {
        assemble_args.push(OsStr::new(define));
    }
    assemble_args.push(OsStr::new("release_bundle_linux-x64_assets"));
    run(flutter.as_os_str(), &assemble_args, root)?;

    let engine_artifacts = flutter_root.join("bin/cache/artifacts/engine");
    let engine = find_named(&engine_artifacts, "libflutter_linux_gtk.so", true)?;
    let icu_data = find_named(&engine_artifacts, "icudtl.dat", true)?;
    let native_output = cargo_target_dir(root).join("fullnative");
    let runner = native_output.join(APP_BINARY);
    let rust_core = native_output.join("libaqloss_rust_core.so");
    let app_so = flutter_output.join("lib/libapp.so");
    let flutter_assets = flutter_output.join("flutter_assets");

    for required in [
        &runner,
        &rust_core,
        &app_so,
        &flutter_assets,
        &engine,
        &icu_data,
    ] {
        if !required.exists() {
            bail!("expected build artifact is missing: {}", required.display());
        }
    }

    let bundle = root.join("build/linux/x64/release/bundle");
    if bundle.exists() {
        fs::remove_dir_all(&bundle)?;
    }
    fs::create_dir_all(&bundle)?;
    copy_file(&runner, &bundle.join(APP_BINARY))?;
    copy_file(&app_so, &bundle.join("lib/libapp.so"))?;
    copy_file(&rust_core, &bundle.join("lib/libaqloss_rust_core.so"))?;
    copy_file(&engine, &bundle.join("lib/libflutter_linux_gtk.so"))?;
    copy_file(&icu_data, &bundle.join("data/icudtl.dat"))?;
    copy_dir(&flutter_assets, &bundle.join("data/flutter_assets"))?;

    println!("Built {APP_ID} at {}", bundle.display());
    println!("Launch with: {}", bundle.join(APP_BINARY).display());
    Ok(bundle)
}

fn main() -> Result<()> {
    let root = project_root()?;
    let command = env::args().nth(1).unwrap_or_else(|| "run".to_owned());
    match command.as_str() {
        "build" | "release" => {
            build(&root)?;
        }
        "run" => {
            let bundle = build(&root)?;
            let status = Command::new(bundle.join(APP_BINARY))
                .current_dir(&bundle)
                .status()?;
            ensure_success(status, OsStr::new(APP_BINARY))?;
        }
        "clean" => {
            for target in [root.join("build/linux"), root.join("build/aqloss_flutter")] {
                if target.exists() {
                    fs::remove_dir_all(target)?;
                }
            }
            println!("Removed Linux application bundles");
        }
        other => bail!("unknown command `{other}`; use build, run, or clean"),
    }
    Ok(())
}
