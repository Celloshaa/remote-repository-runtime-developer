#[allow(dead_code)]
#[path = "../cloudflared.rs"]
mod cloudflared;
#[allow(dead_code)]
#[path = "../pins.rs"]
mod pins;

use std::env;
use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};

fn main() {
    if let Err(error) = run() {
        eprintln!("cloudflared-package failed: {error:#}");
        std::process::exit(1);
    }
}

fn run() -> Result<()> {
    let mut root = None;
    let mut goos = None;
    let mut goarch = None;
    let mut output = None;
    let args = env::args().skip(1).collect::<Vec<_>>();
    let mut index = 0;
    while index < args.len() {
        let target = match args[index].as_str() {
            "--root" => &mut root,
            "--goos" => &mut goos,
            "--goarch" => &mut goarch,
            "--output" => &mut output,
            other => bail!("unknown argument {other:?}"),
        };
        index += 1;
        let value = args
            .get(index)
            .with_context(|| format!("{} requires a value", args[index - 1]))?;
        *target = Some(value.clone());
        index += 1;
    }

    let root = PathBuf::from(root.context("--root is required")?);
    let goos = goos.context("--goos is required")?;
    let goarch = goarch.context("--goarch is required")?;
    let output = PathBuf::from(output.context("--output is required")?);
    let pins = pins::load(&root)?;
    let binary = cloudflared::package_for(&root, &pins, &goos, &goarch)?;
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(&binary, &output).with_context(|| {
        format!(
            "cannot copy patched cloudflared {} to {}",
            binary.display(),
            output.display()
        )
    })?;
    println!("{}", output.display());
    Ok(())
}
