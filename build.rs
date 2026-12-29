//! Встраивает иконку и описание в lisa.exe (Windows).
//! Сжимает встроенные списки фильтров рекламы (assets/adblock → src/adblock/lists.rs).
//!
//! Бета-версия (`AXIOM_BETA_BUILD=N`, её задаёт .github/workflows/beta.yml)
//! получает версию файла `X.Y.Z.N`: по ней более новая копия узнаёт, что
//! установленная старее (src/system/refresh.rs). У выпуска четвёртое число — 0.

fn main() {
    println!("cargo:rerun-if-changed=assets/lisa.ico");
    println!("cargo:rerun-if-env-changed=AXIOM_BETA_BUILD");
    let beta = beta_build();
    filter_lists();
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/lisa.ico")
            .set("FileDescription", "Lisa Browser")
            .set("ProductName", "Lisa")
            .set("CompanyName", "Lisa")
            .set(
                "LegalCopyright",
                "2026 Lisa Browser; based on Axiom by Axiom contributors",
            );
        if let Some(n) = beta {
            let part = |name: &str| -> u64 {
                std::env::var(name)
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0)
            };
            let version = (part("CARGO_PKG_VERSION_MAJOR") << 48)
                | (part("CARGO_PKG_VERSION_MINOR") << 32)
                | (part("CARGO_PKG_VERSION_PATCH") << 16)
                | u64::from(n);
            let text = format!("{}-beta.{n}", env!("CARGO_PKG_VERSION"));
            res.set_version_info(winresource::VersionInfo::FILEVERSION, version)
                .set_version_info(winresource::VersionInfo::PRODUCTVERSION, version)
                .set("FileVersion", &text)
                .set("ProductVersion", &text);
        }
        if let Err(err) = res.compile() {
            println!("cargo:warning=иконка не встроена: {err}");
        }
    }
}

/// `assets/adblock/<id>.txt` → `OUT_DIR/<id>.txt.z` (deflate). Комментарии внутри
/// списка выбрасываем, заголовок (версия, дата, лицензия) оставляем.
fn filter_lists() {
    use std::{env, fs, path::PathBuf};

    let Some(out_dir) = env::var_os("OUT_DIR") else {
        panic!("cargo не задал OUT_DIR");
    };
    // Отпечаток встроенных списков: по нему узнаёт, что правила уже скомпилированы из них.
    let mut stamp: u64 = 0xcbf2_9ce4_8422_2325;
    for id in ["easylist", "ruadlist"] {
        let src = format!("assets/adblock/{id}.txt");
        println!("cargo:rerun-if-changed={src}");
        let text = match fs::read_to_string(&src) {
            Ok(text) => text,
            Err(err) => panic!("нет списка фильтров {src}: {err}"),
        };
        let mut kept = String::with_capacity(text.len());
        let mut header = true;
        for line in text.lines() {
            let comment = line.starts_with('!') || line.starts_with('[');
            header &= comment;
            if line.trim().is_empty() || (comment && !header) {
                continue;
            }
            kept.push_str(line);
            kept.push('\n');
        }
        for b in kept.bytes() {
            stamp = (stamp ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
        let packed = miniz_oxide::deflate::compress_to_vec(kept.as_bytes(), 10);
        let out = PathBuf::from(&out_dir).join(format!("{id}.txt.z"));
        if let Err(err) = fs::write(&out, packed) {
            panic!("не записать {}: {err}", out.display());
        }
    }
    println!("cargo:rustc-env=AXIOM_ADBLOCK_LISTS={stamp:016x}");
}

/// Номер бета-версии: целое от 1 до 65535 (столько вмещает версия файла Windows).
/// Неверное значение — ошибка сборки, а не тихий выпуск под видом теста.
fn beta_build() -> Option<u16> {
    let raw = std::env::var("AXIOM_BETA_BUILD").ok()?;
    match raw.parse::<u16>() {
        Ok(n) if n > 0 && raw.bytes().all(|b| b.is_ascii_digit()) => Some(n),
        _ => panic!("AXIOM_BETA_BUILD должен быть числом от 1 до 65535, а не {raw:?}"),
    }
}
