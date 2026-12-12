//! cypress-zh —— 给 Cypress 桌面客户端加一层中文化，纯单文件、零依赖。
//!
//! 支持 Windows / macOS / Linux，对 Windows 与 macOS 的默认安装位置会自动探测。
//! 只改三处：启动器页面、测试运行器外壳页面的 HTML（注入一段 DOM 词典脚本），
//! 以及主进程菜单模板里的 `label:"..."` 字面量。全部可一键还原。

use std::env;
use std::io::{IsTerminal, Read};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const OVERLAY_JS: &str = include_str!("../assets/overlay.js");
const WORDS_TSV: &str = include_str!("../assets/words.tsv");
const MENU_TSV: &str = include_str!("../assets/menu.tsv");

const BEGIN: &str = "<!-- cypress-zh:BEGIN -->";
const END: &str = "<!-- cypress-zh:END -->";
const BACKUP_DIR: &str = "_zh-cn-backup";

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() -> ExitCode {
    let argv: Vec<String> = env::args().skip(1).collect();
    let (mut cmd, dir) = parse_args(&argv);
    // 把 Cypress 目录拖到程序图标上时，直接汉化
    if cmd == "help" && dir.is_some() {
        cmd = "install".into();
    }

    match cmd.as_str() {
        "help" => {
            usage();
            // 双击打开（无参数、对着终端）时别一闪而过
            if argv.is_empty() && std::io::stdin().is_terminal() {
                println!("\n按回车键退出……");
                let mut buf = [0u8; 1];
                let _ = std::io::stdin().read(&mut buf);
            }
            ExitCode::SUCCESS
        }
        "version" => {
            println!("cypress-zh {}", VERSION);
            ExitCode::SUCCESS
        }
        _ => {
            let app = match resolve_app(dir.as_deref()) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("错误：{}", e);
                    eprintln!("可以手动指定目录，例如：cypress-zh install --dir \"C:\\Users\\me\\AppData\\Local\\Cypress\\Cache\\16.5.1\\Cypress\"");
                    return ExitCode::FAILURE;
                }
            };
            let target = Target::new(app);
            if let Err(e) = target.validate() {
                eprintln!("错误：{}", e);
                return ExitCode::FAILURE;
            }
            println!("Cypress 目录：{}", target.root.display());
            if let Some(v) = target.version() {
                println!("检测到版本：{}", v);
            }
            let ok = match cmd.as_str() {
                "install" => target.install(),
                "revert" => target.revert(),
                "status" => target.status(),
                _ => unreachable!(),
            };
            if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
    }
}

fn usage() {
    println!(
        "cypress-zh {} —— Cypress 界面中文化（Windows / macOS / Linux）

用法：
  cypress-zh install [--dir <Cypress目录>]    汉化（可重复执行，幂等）
  cypress-zh revert  [--dir <Cypress目录>]    还原成英文
  cypress-zh status  [--dir <Cypress目录>]    查看当前状态
  cypress-zh help                             显示这段帮助
  cypress-zh version                          显示版本

--dir 可省略：会自动在以下位置找最新版本
  Windows  %LOCALAPPDATA%\\Cypress\\Cache\\<版本>\\Cypress
  macOS    ~/Library/Caches/Cypress/<版本>/Cypress.app
  Linux    ~/.cache/Cypress/<版本>/Cypress

没装到默认位置时，把 Cypress 目录或 .app 拖到程序图标上也可以。

改完请重启 Cypress；已经开着的窗口按 Ctrl+Shift+R（macOS: Cmd+Shift+R）强制刷新。",
        VERSION
    );
}

fn parse_args(argv: &[String]) -> (String, Option<String>) {
    let mut cmd = String::from("help");
    let mut dir: Option<String> = None;
    let mut i = 0;
    while i < argv.len() {
        let a = argv[i].as_str();
        match a {
            "-h" | "--help" | "help" => cmd = "help".into(),
            "-V" | "--version" | "version" => cmd = "version".into(),
            "install" | "--install" => cmd = "install".into(),
            "revert" | "uninstall" | "--revert" => cmd = "revert".into(),
            "status" | "--status" => cmd = "status".into(),
            "-d" | "--dir" => {
                if i + 1 < argv.len() {
                    dir = Some(argv[i + 1].clone());
                    i += 1;
                }
            }
            other => {
                if !other.starts_with('-') && dir.is_none() {
                    dir = Some(other.to_string());
                }
            }
        }
        i += 1;
    }
    (cmd, dir)
}

/* ---------- 目录探测 ---------- */

fn resolve_app(input: Option<&str>) -> Result<PathBuf, String> {
    if let Some(p) = input {
        let p = PathBuf::from(p);
        if let Some(app) = as_app_root(&p) {
            return Ok(app);
        }
        return Err(format!("这个路径看起来不是 Cypress 安装目录：{}", p.display()));
    }
    if let Ok(p) = env::var("CYPRESS_ZH_DIR") {
        if let Some(app) = as_app_root(Path::new(&p)) {
            return Ok(app);
        }
    }
    let mut roots: Vec<PathBuf> = Vec::new();
    for dir in cache_dirs() {
        collect_from_cache(&dir, &mut roots);
    }
    if roots.is_empty() {
        return Err("没找到 Cypress 安装目录，请用 --dir 指定".into());
    }
    roots.sort_by(|a, b| version_of_dir(b).cmp(&version_of_dir(a)));
    Ok(roots.remove(0))
}

fn as_app_root(p: &Path) -> Option<PathBuf> {
    let cands = [
        p.to_path_buf(),
        p.join("resources").join("app"),
        p.join("Contents").join("Resources").join("app"),
    ];
    for c in cands {
        if c.join("packages").join("launchpad").join("dist").exists() {
            return Some(c);
        }
    }
    None
}

fn cache_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    #[cfg(windows)]
    {
        if let Ok(v) = env::var("LOCALAPPDATA") {
            out.push(PathBuf::from(v).join("Cypress").join("Cache"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(h) = env::var("HOME") {
            out.push(PathBuf::from(h).join("Library").join("Caches").join("Cypress"));
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Ok(h) = env::var("HOME") {
            out.push(PathBuf::from(h).join(".cache").join("Cypress"));
        }
    }
    out
}

fn collect_from_cache(cache: &Path, out: &mut Vec<PathBuf>) {
    let entries = match fs::read_dir(cache) {
        Ok(e) => e,
        Err(_) => return,
    };
    for e in entries.flatten() {
        let p = e.path();
        if !p.is_dir() {
            continue;
        }
        for sub in ["Cypress", "Cypress.app"] {
            if let Some(app) = as_app_root(&p.join(sub)) {
                out.push(app);
            }
        }
    }
}

fn version_of_dir(app: &Path) -> Vec<u64> {
    // <app>/../../.. == .../Cache/<版本>/Cypress(或 Cypress.app)
    let mut p = app.to_path_buf();
    for _ in 0..2 {
        p.pop();
    }
    let name = p
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    name.split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<u64>().unwrap_or(0))
        .collect()
}

/* ---------- 目标文件 ---------- */

struct Target {
    root: PathBuf,
}

impl Target {
    fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn launchpad_html(&self) -> PathBuf {
        self.root
            .join("packages")
            .join("launchpad")
            .join("dist")
            .join("index.html")
    }

    fn runner_html(&self) -> PathBuf {
        self.root
            .join("packages")
            .join("app")
            .join("dist")
            .join("index.html")
    }

    fn menu_js(&self) -> PathBuf {
        self.root
            .join("packages")
            .join("server")
            .join("start-cypress.bundle.js")
    }

    fn v8_cache(&self) -> PathBuf {
        self.root
            .join("packages")
            .join("server")
            .join("start-cypress.bundle.js.cache")
    }

    fn backup_dir(&self) -> PathBuf {
        self.root.join(BACKUP_DIR)
    }

    fn version(&self) -> Option<String> {
        let p = self.root.join("package.json");
        let s = fs::read_to_string(p).ok()?;
        let key = "\"version\"";
        let i = s.find(key)?;
        let rest = &s[i + key.len()..];
        let start = rest.find('"')?;
        let rest = &rest[start + 1..];
        let end = rest.find('"')?;
        Some(rest[..end].to_string())
    }

    fn validate(&self) -> Result<(), String> {
        if !self.launchpad_html().exists() {
            return Err(format!(
                "找不到 {}，这不是一个完整的 Cypress 解包目录",
                self.launchpad_html().display()
            ));
        }
        Ok(())
    }

    fn install(&self) -> bool {
        let block = build_block();
        let mut ok = true;
        for (label, path, tag) in [
            ("启动器页面", self.launchpad_html(), "launchpad"),
            ("运行器页面", self.runner_html(), "runner"),
        ] {
            match self.inject_html(&path, &block, label, tag) {
                Ok(_) => {}
                Err(e) => {
                    eprintln!("[{}] 失败：{}", label, e);
                    ok = false;
                }
            }
        }
        match self.patch_menu() {
            Ok(_) => {}
            Err(e) => {
                eprintln!("[菜单栏] 失败：{}", e);
                ok = false;
            }
        }
        if ok {
            println!("\n汉化完成。重启 Cypress 生效；已打开的窗口按 Ctrl+Shift+R 强制刷新。");
        }
        ok
    }

    fn revert(&self) -> bool {
        let mut ok = true;
        for (label, path) in [
            ("启动器页面", self.launchpad_html()),
            ("运行器页面", self.runner_html()),
        ] {
            match self.strip_html(&path, label) {
                Ok(_) => {}
                Err(e) => {
                    eprintln!("[{}] 失败：{}", label, e);
                    ok = false;
                }
            }
        }
        match self.restore_menu() {
            Ok(_) => {}
            Err(e) => {
                eprintln!("[菜单栏] 失败：{}", e);
                ok = false;
            }
        }
        if ok {
            println!("\n已还原为英文。重启 Cypress 生效。");
        }
        ok
    }

    fn status(&self) -> bool {
        println!();
        for (label, path) in [
            ("启动器页面", self.launchpad_html()),
            ("运行器页面", self.runner_html()),
        ] {
            if path.exists() {
                let s = fs::read_to_string(&path).unwrap_or_default();
                println!(
                    "{:<8}{}",
                    label,
                    if s.contains(BEGIN) { "已汉化" } else { "英文" }
                );
            } else {
                println!("{:<8}不存在", label);
            }
        }
        if self.menu_js().exists() {
            let s = fs::read_to_string(self.menu_js()).unwrap_or_default();
            let marker = menu_pairs()
                .first()
                .map(|(_, zh)| format!("label:\"{}\"", zh))
                .unwrap_or_default();
            println!(
                "{:<8}{}",
                "菜单栏",
                if s.contains(&marker) { "已汉化" } else { "英文" }
            );
        }
        println!("{:<8}{}", "词条", format!("{} 条", word_pairs().len()));
        true
    }

    /* ---- HTML 注入 ---- */

    fn inject_html(&self, path: &Path, block: &str, label: &str, tag: &str) -> Result<(), String> {
        let html = fs::read_to_string(path).map_err(|e| format!("读取失败：{}", e))?;
        if !html.contains(BEGIN) {
            self.backup(path, tag)?;
        }
        let base = strip_block(&html);
        if !base.contains("</body>") {
            return Err("页面结构异常，找不到 </body>".into());
        }
        let out = base.replacen("</body>", &format!("{}</body>", block), 1);
        fs::write(path, out).map_err(|e| format!("写入失败：{}", e))?;
        println!("[{:<6}] 已注入：{}", label, file_name(path));
        Ok(())
    }

    fn strip_html(&self, path: &Path, label: &str) -> Result<(), String> {
        if !path.exists() {
            println!("[{}] 不存在，跳过", label);
            return Ok(());
        }
        let html = fs::read_to_string(path).map_err(|e| format!("读取失败：{}", e))?;
        if !html.contains(BEGIN) {
            println!("[{:<6}] 本来就是英文，跳过", label);
            return Ok(());
        }
        fs::write(path, strip_block(&html)).map_err(|e| format!("写入失败：{}", e))?;
        println!("[{:<6}] 已还原：{}", label, file_name(path));
        Ok(())
    }

    /* ---- 菜单栏 ---- */

    fn patch_menu(&self) -> Result<(), String> {
        let path = self.menu_js();
        if !path.exists() {
            return Err("找不到主进程 bundle".into());
        }
        let mut src = fs::read_to_string(&path).map_err(|e| format!("读取失败：{}", e))?;
        let mut hits = 0usize;
        for (en, zh) in menu_pairs() {
            for quote in ['"', '\''] {
                let from = format!("label:{}{}{}", quote, en, quote);
                let to = format!("label:{}{}{}", quote, zh, quote);
                let n = src.matches(&from).count();
                if n > 0 {
                    src = src.replace(&from, &to);
                    hits += n;
                }
            }
        }
        if hits == 0 {
            println!("[菜单栏  ] 已是中文，跳过");
            return Ok(());
        }
        if !self.backup(&path, "menu")?.exists() {
            return Err("备份失败".into());
        }
        fs::write(&path, src).map_err(|e| format!("写入失败：{}", e))?;
        println!("[菜单栏  ] 已汉化 {} 处标签", hits);
        self.drop_v8_cache();
        Ok(())
    }

    fn restore_menu(&self) -> Result<(), String> {
        let path = self.menu_js();
        if !path.exists() {
            return Err("找不到主进程 bundle".into());
        }
        let bak = self.backup_dir().join(format!("menu-{}", file_name(&path)));
        if bak.exists() {
            fs::copy(&bak, &path).map_err(|e| format!("还原失败：{}", e))?;
            println!("[菜单栏  ] 已从备份还原");
        } else {
            // 没有备份时按词表反向替换
            let mut src = fs::read_to_string(&path).map_err(|e| format!("读取失败：{}", e))?;
            let mut hits = 0usize;
            for (en, zh) in menu_pairs() {
                for quote in ['"', '\''] {
                    let from = format!("label:{}{}{}", quote, zh, quote);
                    let to = format!("label:{}{}{}", quote, en, quote);
                    hits += src.matches(&from).count();
                    src = src.replace(&from, &to);
                }
            }
            if hits == 0 {
                println!("[菜单栏  ] 本来就是英文，跳过");
                return Ok(());
            }
            fs::write(&path, src).map_err(|e| format!("写入失败：{}", e))?;
            println!("[菜单栏  ] 已反向还原 {} 处标签", hits);
        }
        self.drop_v8_cache();
        Ok(())
    }

    fn drop_v8_cache(&self) {
        let cache = self.v8_cache();
        if !cache.exists() {
            return;
        }
        let dst = self.backup_dir().join("start-cypress.bundle.js.cache");
        if let Some(parent) = dst.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::rename(&cache, &dst).is_ok() {
            println!("[菜单栏  ] 已移走旧的 V8 编译缓存，下次启动自动重建");
        }
    }

    fn backup(&self, path: &Path, tag: &str) -> Result<PathBuf, String> {
        let dir = self.backup_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("备份目录创建失败：{}", e))?;
        let dst = dir.join(format!("{}-{}", tag, file_name(path)));
        if !dst.exists() {
            fs::copy(path, &dst).map_err(|e| format!("备份失败：{}", e))?;
            println!("[备份    ] {}", dst.display());
        }
        Ok(dst)
    }
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| p.display().to_string())
}

fn strip_block(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(b) = rest.find(BEGIN) {
        out.push_str(&rest[..b]);
        match rest[b..].find(END) {
            Some(e) => rest = &rest[b + e + END.len()..],
            None => {
                rest = "";
                break;
            }
        }
        // 吃掉标记后面的换行
        rest = rest.strip_prefix("\r\n").or_else(|| rest.strip_prefix("\n")).unwrap_or(rest);
    }
    out.push_str(rest);
    out
}

fn build_block() -> String {
    let pairs = word_pairs();
    let mut js = String::with_capacity(OVERLAY_JS.len() + pairs.len() * 60);
    js.push_str("[\n");
    for (i, (en, zh)) in pairs.iter().enumerate() {
        js.push_str(&format!(
            "    [{}, {}]{}",
            js_str(en),
            js_str(zh),
            if i + 1 == pairs.len() { "\n" } else { ",\n" }
        ));
    }
    js.push_str("  ]");
    let overlay = OVERLAY_JS.replace("__EXACT__", &js);
    format!("{}\n<script>\n{}\n</script>\n{}\n", BEGIN, overlay.trim_end(), END)
}

fn js_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '<' => out.push_str("\\u003c"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn read_tsv(src: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in src.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((en, zh)) = line.split_once('\t') {
            let en = en.trim_end().to_string();
            let zh = zh.trim().to_string();
            if !en.is_empty() && !zh.is_empty() {
                out.push((en, zh));
            }
        }
    }
    out
}

fn word_pairs() -> Vec<(String, String)> {
    read_tsv(WORDS_TSV)
}

fn menu_pairs() -> Vec<(String, String)> {
    read_tsv(MENU_TSV)
}
