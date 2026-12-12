# cypress-zh

给 [Cypress](https://www.cypress.io/) 桌面客户端加一层**中文界面**。

Cypress 官方没有多语言，界面上没有语言开关。这个工具的做法是：

- 在启动器页面和测试运行器页面的 HTML 里注入一小段脚本，按词典把界面文案换成中文（DOM 层，不动业务逻辑）
- 改主进程菜单模板里的 `label:"..."`，让窗口顶部菜单栏也变中文
- 所有改动**可一键还原**，原始文件自动备份

> 只是一个可执行文件，**不需要 Python / Node / Java 之类的环境**。Windows 和 macOS 都有对应版本。

## 下载

到 [Releases](https://github.com/dgkm520/cypress-zh/releases) 下载对应系统的文件：

| 系统 | 文件 | 用法 |
| --- | --- | --- |
| Windows | `cypress-zh-windows-x64.exe` | 命令行里跑，或把 Cypress 目录拖到它上面 |
| macOS | `cypress-zh-macos-arm64` / `-x64` | `./cypress-zh-macos-arm64 install` |

macOS 首次运行如提示来源不明：

```bash
xattr -d com.apple.quarantine ./cypress-zh-macos-arm64
```

## 用法

```bash
cypress-zh install     # 汉化（重复执行没关系）
cypress-zh revert      # 还原成英文
cypress-zh status      # 看当前状态
cypress-zh help        # 帮助
```

**路径一般不用管**，程序会自动找最新装的 Cypress：

- Windows `%LOCALAPPDATA%\Cypress\Cache\<版本>\Cypress`
- macOS `~/Library/Caches/Cypress/<版本>/Cypress.app`
- Linux `~/.cache/Cypress/<版本>/Cypress`

装在别处时：

```bash
cypress-zh install --dir "D:\tools\cypress"
cypress-zh install --dir "/Applications/Cypress.app"
```

Windows 也可以直接把 Cypress 文件夹拖到 exe 图标上，等价于 `install`。

**改完要重启 Cypress**；已经开着的窗口按 `Ctrl+Shift+R`（macOS `Cmd+Shift+R`）强制刷新即可。

## 还原

```bash
cypress-zh revert
```

原始文件在 `<Cypress>/resources/app/_zh-cn-backup/` 下，连同 `status` 显示的英文状态一起，可以用来核对。

## 覆盖范围与已知限制

已覆盖：

- 启动器窗口：项目列表、测试类型、选择浏览器、组件测试向导、Cypress 云与 CI 卡片
- 运行器窗口：Specs / Runs / Debug / Settings 导航、“Create your first spec”空状态、云与通知相关文案
- 窗口菜单栏：文件 / 编辑 / 视图 / 窗口 / 帮助 / 开发者工具

不覆盖（或只能部分生效）：

- **命令日志面板**（跑用例时左侧那一列）是另一份文档，只在其与主页面同源时能借 iframe 顺带处理，不保证
- 品牌与技术名词保持原样：`Cypress`、`Electron`、`Edge`、`Chrome`、`v16.5.1`、项目路径
- 三段式长句里夹着变量时可能漏翻——漏的那句会保持英文，不影响使用

## 升级 Cypress 之后

升级会重装 `resources/app`，汉化会丢。重新跑一次 `install` 即可。

## 自己加词条

词典在 `assets/words.tsv`（界面正文）和 `assets/menu.tsv`（菜单栏），一行一条，`英文<TAB>中文`，`#` 开头是注释：

```
Scaffold example specs	生成示例测试文件
```

匹配方式是「文本节点去掉首尾空格后完全相等」，另外也会匹配 `title / placeholder / aria-label / alt` 属性。改完重新 `cargo build --release` 得到新程序（词表编进二进制里，运行时不需要额外文件）。

## 从源码构建

```bash
cargo build --release
# Windows: target/release/cypress-zh.exe
# macOS/Linux: target/release/cypress-zh
```

零第三方依赖，只要是能装 Rust 的机器就能编。推 tag 时 GitHub Actions 会自动出 Windows / macOS 的包。

## 原理

1. `packages/launchpad/dist/index.html`、`packages/app/dist/index.html`
   —— Cypress 内置服务器每次启动时直接从磁盘读这两个文件，所以在 `</body>` 前插入 `<script>` 就能生效。
2. `packages/server/start-cypress.bundle.js`
   —— 主进程用 `Menu.buildFromTemplate` 建菜单，标签是明文字面量，替换 `label:"File"` 这类即可。
   改完要把 `start-cypress.bundle.js.cache`（V8 编译缓存）挪走，否则可能跑到旧代码。

## License

MIT
