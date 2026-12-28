# Windows 交叉编译 Linux 程序并交付 Aunix 测试指南

本文说明怎样在 Windows 上直接交叉编译出 Linux 可执行程序，复制到 Aunix 虚拟机上运行和测试。全程不使用 WSL 编译。

来源分两类，文中逐条标注：

- **已验证**：
  - PLAN-1061/1068 的静态 musl 交付（`scripts/prepare_ace_linux.py`，规范见 [ace-linux-suite](../specs/auto-test-case/ace-linux-suite.md)）。
  - **PLAN-153（2026-12-07）**：Windows 交叉编译 `auto-ui-tool`（124 MB）与 `auto`（core）为 `x86_64-unknown-linux-gnu`（`x86_64-linux-gnu.2.42`），通过 Aunix OpenSSL sysroot、NixOS `nix-ld` + ELF64 `LD_LIBRARY_PATH` 拼装，在 Aunix COSMIC Wayland 会话上实测通过（`scripts/prepare_autoui_linux.py` 与 `scripts/aunix_wayland_suite.py`）。

## 1. 为什么要用 Zig

Windows 默认的 Rust 目标是 `x86_64-pc-windows-msvc`，链接器 `link.exe` 只认 PE/COFF，不会输出 ELF。换成 Linux 目标后 rustc 能生成机器码，但默认找不到能链接 ELF 的链接器，通常在链接阶段报 `linker "cc" not found`。

传统解法要么在 Linux 上编译（WSL 或另一台机器），要么在 Windows 上装一套交叉 gcc 和 sysroot。Zig 自带 libc 并能一次指定目标，`zig cc` 一个可执行文件就替代了整套交叉工具链，所以选它。这不是本项目特有的选择，是 Rust 社区做 Linux 交叉编译的常见做法。

Zig 只提供 libc。它不能下载或提供 X11、Wayland、GL 等第三方库（`zig fetch` 只管 Zig 自己的包）。这类依赖怎么处理见第 5 节。

## 2. 环境

| 项 | 值 | 状态 |
| --- | --- | --- |
| Windows Rust | 1.98.0（2026-08-18） | 已验证 |
| Zig | 0.15.1，`D:/soft/zig/zig.exe` | 已验证 |
| Rust target | `x86_64-unknown-linux-musl`、`x86_64-unknown-linux-gnu`，均已经 `rustup target add` 安装 | 已安装 |
| Aunix | `visus@192.168.29.131`，NixOS 26.05，x86_64，内核 `6.18.57`，`glibc 2.42`，COSMIC Wayland（`wayland-1`），Python 3.13.15 | 已验证（PLAN-153 实测） |
| 传输 | SSH/SCP，密码 `visus` | 已验证 |

Aunix 每次使用前重新实测版本，不要沿用上表。1061 用过的 `elf-linker` 目录已不存在，需要时重新从 Aunix 取。

## 3. 选择目标 ABI

| 目标 | 适用 | 限制 |
| --- | --- | --- |
| `x86_64-unknown-linux-musl`（静态） | 纯计算程序、测试 runner、不动态加载共享库的工具 | 进程内只有一套 musl libc |
| `x86_64-unknown-linux-gnu`（动态，钉 glibc 版本） | 会动态加载系统共享库的程序，例如图形程序 | 要求目标机 glibc 不低于钉定的版本 |

规则：

- 1061 的静态 musl 产物只是 Hello 级别和测试 runner，没有动态加载图形库。
- 图形程序不要用 musl 静态。静态 musl 进程去 `dlopen` 一个由 glibc 构建的 Wayland 或 GL 共享库，会让两套 libc 混在一个进程里，容易出错。
- glibc 版本以 Aunix 上 `ldd --version` 的实测值为准。Zig 按这个版本的符号版本来链接，产物在目标机上才能直接运行。

glibc 动态目标已于 **PLAN-153（2026-12-07）** 在 `auto-ui-tool` 与 `auto` 上实测通过，见 4.2。

## 4. 构建

### 4.1 musl 静态（已验证）

`scripts/prepare_ace_linux.py` 的做法是写两个批处理包装器，再通过环境变量交给 cargo：

```text
zig-cc.cmd:  @"D:\soft\zig\zig.exe" cc -target x86_64-linux-musl %*
zig-ar.cmd:  @"D:\soft\zig\zig.exe" ar %*
```

```text
CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=<work>/zig-cc.cmd
CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS=-C linker-flavor=gcc -C link-self-contained=no
ZIG_GLOBAL_CACHE_DIR=<work>/zig-cache
ZIG_LOCAL_CACHE_DIR=<work>/zig-local
```

直接调 rustc 时等价参数是：

```text
rustc --edition 2021 --target x86_64-unknown-linux-musl \
  -C linker=<zig-cc.cmd> -C linker-flavor=gcc -C link-self-contained=no ...
```

C 代码同样用 `zig cc -target x86_64-linux-musl -std=c11` 编译。

完整的 ace-linux 交付包入口是：

```bash
python -B scripts/prepare_ace_linux.py --out <绝对交付包路径> --zig D:/soft/zig/zig.exe --elf-linker <供VM执行的ELF链接器>
```

其中 `--elf-linker` 是给 Aunix 上运行的 A2C 编译器用的本机 GNU 风格链接器，不是 Windows 侧的链接器，要从 Aunix 取。普通 Rust 交叉编译不需要它。

### 4.2 glibc 动态（已验证 · PLAN-153 实测）

与 4.1 相同的包装器方式，但有**四处关键差异**：

```text
zig-cc.cmd:   @"D:\soft\zig\zig.exe" cc -target x86_64-linux-gnu.2.42 %*
zig-cxx.cmd:  @"D:\soft\zig\zig.exe" c++ -target x86_64-linux-gnu.2.42 %*
zig-ar.cmd:   @"D:\soft\zig\zig.exe" ar %*
```

```text
CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=<work>/zig-ld.cmd   # 或 zig-cc.cmd（见第 8 节 /STACK 坑点）
CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS=-C linker-flavor=gcc
CC_x86_64_unknown_linux_gnu=<work>/zig-cc.cmd
CXX_x86_64_unknown_linux_gnu=<work>/zig-cxx.cmd
AR_x86_64_unknown_linux_gnu=<work>/zig-ar.cmd
CRATE_CC_NO_DEFAULTS=1
CFLAGS_x86_64_unknown_linux_gnu=-fPIC
CXXFLAGS_x86_64_unknown_linux_gnu=-fPIC
```

注意：**不要传 `-C link-self-contained=no`**！该参数仅适用于 `musl` 目标，在 `x86_64-unknown-linux-gnu` 上 `rustc` 会直接报错 `option '-C link-self-contained' is not supported on this target`。

`-target` 里的 glibc 版本写成 Aunix `ldd --version` 实测值（当前 `x86_64-linux-gnu.2.42`）。首次构建时先编目标包看实际链接期报错，再按第 5 节处置，不要预先搭全量 sysroot。

## 5. 第三方库：运行期加载与链接期依赖

交叉编译能否成功，取决于每个系统库是运行期加载还是链接期依赖，而不是能否在 Windows 上拿到它。

| 类别 | 构建期需要什么 | 例子 |
| --- | --- | --- |
| 运行期动态加载（`dlopen`） | 什么都不需要，只要目标机上装了 | Wayland 协议库、xkbcommon、GL/EGL、X11 |
| 链接期依赖（`-sys` crate 在构建脚本里调 `pkg-config`） | 目标平台的头文件和 `.so`，或改为内置编译 | 视具体 crate 而定 |

iced 0.14 / winit 0.30.13 栈对 Wayland、xkbcommon、EGL/GL、Vulkan、fontconfig、freetype 均为运行期动态加载（`dlopen`），已于 PLAN-153 实测验证；`auto-ui-tool` 与 `auto` 的 `NEEDED` 仅含 `libssl.so.3`、`libcrypto.so.3`、`libm.so.6`、`libc.so.6`、`ld-linux-x86-64.so.2`。

其中：
- **`libsqlite3-sys`、`zstd-sys`、`lzma-sys`、`bzip2-sys`、`ring`** 均命中阶梯第 1 步（C 源码内置 + `zig cc -fPIC` 编译）。
- **`openssl-sys`**（`reqwest -> native-tls` 引入）命中阶梯第 2 步：从 Aunix SCP 取回 `/nix/store/*openssl*-dev/include/openssl` 与 `/run/current-system/sw/share/nix-ld/lib/lib{ssl,crypto}.so.3`（并复制无版本号 `.so` 供链接器查找），通过 `OPENSSL_INCLUDE_DIR`、`OPENSSL_LIB_DIR`、`OPENSSL_NO_VENDOR=1` 传入。

如果构建报错显示存在链接期依赖，按下面的顺序处置，每一步记录命中者和摘要，不叠加使用：

1. **源码内置**：开 crate 的 vendored 或 bundled 特性，由构建脚本调 `zig cc` 把库从源码编进去。Windows 上不需要任何外部文件。`libsqlite3-sys`、`openssl-sys` 属于这类。
2. **从 Aunix 取 sysroot**：把目标机上的 `.so` 和头文件 SCP 回来，通过 `PKG_CONFIG_*` 环境变量和 `-L` 指给构建脚本。1061 的 GNU 动态路径就是这样取本机链接器的。
3. **用 Zig 交叉编译该库源码**：`zig cc -target x86_64-linux-gnu.<版本>` 当交叉 gcc 用，把产出的 `.a` 或 `.so` 链接进去。最重，只在前两步都不通时用。

处置后仍不可行时，回到计划负责人处重新裁定目标 ABI。不要自行回退到 WSL 或 musl。

## 6. 交付到 Aunix

1. **记录摘要**。Windows 上对每个产物算 SHA-256，和源码修订、Cargo.lock 摘要、工具版本、目标 ABI 一起写进清单。
2. **SCP 上传**到计划专属目录，不覆盖其他计划的材料：

   ```bash
   scp -r D:/autostack/plan-artifacts/<计划>/bundle-r1 visus@192.168.29.131:/home/visus/plan-artifacts/<计划>/
   ```

3. **Aunix 上核对摘要**。清单和每个文件的 SHA-256 都要和 Windows 侧一致，不一致就在创建执行目录之前拒绝。

规则：

- Aunix 只做准入和本地运行，不在上面编译（禁止 lazy build）。
- 缺工具、错目标、过期包都要具名失败，不能静默跳过。
- 输出写到 Aunix 上新建的结果目录，带版本、修订和清单 SHA-256。

1061 的实测耗时供参考：SCP 约 4 到 6 秒，Hello 四路在 Aunix 上各不到 0.01 秒。

## 7. 在 Aunix 上验证

按顺序做，每一步失败就停：

1. **架构与解释器**

   ```bash
   file <产物>
   readelf -h <产物>        # 期望 x86-64 ELF
   readelf -d <产物>         # 静态产物应无 INTERP；动态产物看 NEEDED 列表
   ldd <产物>               # 每一项都要能解析，不能有 "not found"
   ```

2. **无残留符号**（例如要求产物不含 X11 时）

   ```bash
   nm -D <产物> | grep -i -E 'XOpenDisplay|libX11'
   ```

3. **最小运行**。先跑 `--version` 或最小用例，核对 stdout 原始字节、stderr 为空、退出码。
4. **真实场景**。由测试入口按清单表达式发现产物，不在 Aunix 上现场编译。1061 的入口是：

   ```bash
   python3 /abs/bundle/ace_linux_suite.py --bundle /abs/bundle --revision <修订> --manifest-sha256 <摘要> --out /abs/result --stage hello
   ```

5. **清理**。确认没有残留进程、端口和临时目录。

带图形界面的程序另有两项前提，要先实测：

- Aunix 上有可用的 Wayland 显示会话。COSMIC 的合成器是原生 Wayland，SSH 进去默认没有会话变量，要确认 `WAYLAND_DISPLAY` 可达。
- 运行期动态加载的每个库在 Aunix 上都存在。

## 8. 通用排障与实测坑点（PLAN-153 沉淀）

在 Windows 上交叉编译复杂 Rust/GUI 程序并交付到 Aunix（NixOS）时，已实测确认以下通用坑点与解法：

1. **`-C link-self-contained=no` 仅限 musl**：`x86_64-unknown-linux-gnu` 上禁止传该选项，仅保留 `-C linker-flavor=gcc`（或省略）。
2. **`build.rs` 的宿主机 vs 目标机条件编译陷阱**：`build.rs` 在 Windows 宿主机编译运行，里面写 `#[cfg(target_os = "windows")]` 会判断**宿主机**而非目标机，导致把 `/STACK:...` 或 `-Wl,--stack,...` 等 Windows 链接参数发射进 Linux ELF 链接命令行，触发 `error: /STACK:67108864: unrecognized file extension`。正确做法是在 `build.rs` 中检查运行期环境变量 `std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")`；若不能改上游 `build.rs`，可在链接器包装脚本中过滤 `/STACK:*`（含 `@response_file` 内）。
3. **NixOS `nix-ld` 与 `ldd` 的路径差异**：
   - Aunix 使用 `/lib64/ld-linux-x86-64.so.2 -> nix-ld`，运行期会自动搜索 `NIX_LD_LIBRARY_PATH`（`/run/current-system/sw/share/nix-ld/lib`，内含 `libssl.so.3`、`libcrypto.so.3`、`libstdc++.so.6`、`libgcc_s.so.1`）。
   - 但 `ldd` 检查依赖时只看 `LD_LIBRARY_PATH`，不读 `NIX_LD_LIBRARY_PATH`；测试脚本覆写 `LD_LIBRARY_PATH` 时必须把 `/run/current-system/sw/share/nix-ld/lib` 一并保留，否则 `ldd` 会误报 `libssl.so.3 => not found`。
4. **NixOS `/nix/store` 多架构（32/64 位）`dlopen` 陷阱（关键）**：
   - Wayland/图形运行期 `dlopen` 库（`libwayland-client.so.0`、`libwayland-egl.so.1`、`libwayland-cursor.so.0`、`libxkbcommon.so.0`、`libEGL.so.1`、`libGL.so.1`、`libvulkan.so.1`、`libfontconfig.so.1`、`libfreetype.so.6`、`libdbus-1.so.3`）**不在** `NIX_LD_LIBRARY_PATH` 中，必须从 `/nix/store/*/lib` 与 `/run/opengl-driver/lib` 拼装进 `LD_LIBRARY_PATH`。
   - `/nix/store/*/lib` 中**同时存在 32 位（`ELFCLASS32`）与 64 位（`ELFCLASS64`）同名字库**，按字母序 `glob` 往往先命中 32 位库，导致运行期 `dlopen` 报 `wrong ELF class: ELFCLASS32`（winit 表现为空指针/panic `NoWaylandLib`）。发现脚本**必须读取 ELF 头**（`e_ident[4] == 2` 且 `e_machine == 0x3E`），只收录 64 位 x86-64 库所在目录。
5. **SSH 访问 COSMIC Wayland 会话与工具发现**：
   - SSH 登录默认没有 `WAYLAND_DISPLAY` 和完整 `$PATH`。同一用户（`visus`）可直接复用活跃 COSMIC 会话：`XDG_RUNTIME_DIR=/run/user/1000`、`WAYLAND_DISPLAY=wayland-1`，并**显式 unset `DISPLAY`**（即使 Aunix 同时跑着 `Xwayland :1`，清空 `DISPLAY` 可防止任何意外回退到 X11）。
   - `python3`、`readelf`、`nm`、`file` 不在默认 SSH `$PATH` 中，需通过 `/nix/store/*-<tool>-*/bin/<tool>` 发现；`aunix_wayland_suite.py` 已内置该发现逻辑。
6. **默认特性含 Windows 专用 crate 时的交叉裁剪**：若某个包默认 feature 启用了仅 Windows 可编译的宿主桥（如 `auto-ui-tools` 的 `ace-vue` → `ace-bridge` → `ace_abi::rust_provider`），交叉构建 Linux 产物时应使用 `--no-default-features`（并在产品代码中将 `WGPU_BACKEND=dx12` 等 Windows 专用环境变量注入加上 `#[cfg(windows)]`）。
7. **Wayland `RedrawRequested` 节流差异**：COSMIC Wayland 下首帧 `RedrawRequested` 可能在订阅注册前到达且后续受 `wl_surface.frame` 节流；依赖帧驱动推进后台 `Init`/continuation 的应用在 Linux 上应配合有界 `16ms` 定时器（仅在有待处理工作时激活，空闲即退订）。

## 9. 已知约束

- `cargo t ace-linux` 是给有源码检出的原生 Linux 用的。Windows 普通入口和 WSL 直接调它时，会在发现和准备之前拒绝。Windows 侧只走 `prepare_ace_linux.py` 加 SCP 的显式交付。
- 跨构建的缓存身份不同。Windows 真构建或运行不能接受 Linux 缓存，Linux VM 也不执行 Windows 的产物。
- 用户的裁定（2026-12-07）：不要在 WSL 里编译，Linux 程序一律在 Windows 上交叉编译。

## 10. 相关文档

- [ace-linux-suite 规范](../specs/auto-test-case/ace-linux-suite.md)
- [PLAN-1061](../plans/archive/1061-ace-linux-suite-isolation.md)：首次建立 Windows 交叉构建加 SCP 交付
- [PLAN-1068](../plans/archive/1068-ace-m2b-three-backend-parity-and-aac-proof.md)：A2C Linux 控制台
- [auto-ui PLAN-153](../../../auto-ui/docs/plans/archived/153-wayland-only-linux-window-stack-and-aunix-acceptance.md)：纯 Wayland 窗口栈与 Aunix 交叉交付实证（已验证）
