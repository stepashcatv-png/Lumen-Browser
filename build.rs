use std::{env, fs, path::PathBuf, process::Command};

fn u16le(buf: &mut Vec<u8>, n: u16) {
    buf.extend(n.to_le_bytes())
}
fn u32le(buf: &mut Vec<u8>, n: u32) {
    buf.extend(n.to_le_bytes())
}

// Supersample the three strokes of the Lumen mark on a rounded tile.
fn bitmap(n: u32) -> Vec<u8> {
    let mut out = Vec::new();
    for v in [40, n, 2 * n, 0x00200001, 0, 4 * n * n, 0, 0, 0, 0] {
        u32le(&mut out, v)
    }
    for y in (0..n).rev() {
        for x in 0..n {
            let mut sum = [0u32; 3];
            let mut a = 0;
            for v in 0..4 {
                for u in 0..4 {
                    let p = (x * 4 + u) as f32 + 0.5;
                    let q = (y * 4 + v) as f32 + 0.5;
                    let (p, q) = (p * 16. / n as f32, q * 16. / n as f32);
                    let dx = ((p - 32.).abs() - 17.).max(0.);
                    let dy = ((q - 32.).abs() - 17.).max(0.);
                    if dx * dx + dy * dy > 225. {
                        continue;
                    }
                    let z = p + (48. - q) * 0.46;
                    let rgb = if (14.0..48.).contains(&q) && (7.0..19.).contains(&z) {
                        [129, 243, 190]
                    } else if (23.0..48.).contains(&q) && (23.0..34.).contains(&z) {
                        [66, 191, 177]
                    } else if (33.0..48.).contains(&q) && (38.0..48.).contains(&z) {
                        [210, 255, 225]
                    } else {
                        [15, 30, 37]
                    };
                    a += 1;
                    for i in 0..3 {
                        sum[i] += rgb[i]
                    }
                }
            }
            for i in (0..3).rev() {
                out.push((sum[i] / a.max(1)) as u8)
            }
            out.push((255 * a / 16) as u8);
        }
    }
    out.resize(out.len() + (n.div_ceil(32) * 4 * n) as usize, 0);
    out
}
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256];
    let mut ico = vec![0, 0, 1, 0];
    u16le(&mut ico, sizes.len() as u16);
    let mut data = Vec::new();
    for n in sizes {
        let bytes = bitmap(n);
        ico.extend([n as u8, n as u8, 0, 0]);
        u16le(&mut ico, 1);
        u16le(&mut ico, 32);
        u32le(&mut ico, bytes.len() as u32);
        u32le(&mut ico, (6 + sizes.len() * 16 + data.len()) as u32);
        data.extend(bytes)
    }
    ico.extend(data);
    fs::write(dir.join("lumen.ico"), ico).unwrap();
    let version = env!("CARGO_PKG_VERSION");
    let rc = format!(
        r#"1 ICON "lumen.ico"
1 VERSIONINFO
FILEVERSION {0},0
PRODUCTVERSION {0},0
FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "ProductName", "Lumen Browser"
   VALUE "FileDescription", "Lumen Browser"
   VALUE "FileVersion", "{version}"
   VALUE "ProductVersion", "{version}"
   VALUE "OriginalFilename", "Lumen-Browser.exe"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END"#,
        version.replace('.', ",")
    );
    fs::write(dir.join("lumen.rc"), rc).unwrap();
    let sdk = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join("Windows Kits/10/bin");
    let rc = fs::read_dir(sdk)
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| d.path().join("x64/rc.exe"))
        .filter(|p| p.is_file())
        .max()
        .unwrap_or_else(|| "rc.exe".into());
    assert!(
        Command::new(rc)
            .current_dir(&dir)
            .args(["/nologo", "lumen.rc"])
            .status()
            .unwrap()
            .success()
    );
    println!("cargo:rustc-link-arg={}", dir.join("lumen.res").display());
}
