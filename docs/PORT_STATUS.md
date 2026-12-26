# Sleepy Desktop 移植进度

## 项目与范围

2026 年 12 月 26 日恢复开发。继续使用 [lingion/sleepy-desktop](https://github.com/lingion/sleepy-desktop) 的 `feat/desktop-port` 和 [PR #1](https://github.com/lingion/sleepy-desktop/pull/1)。本次调查时，远端分支为 `454af3d`，默认分支 `main` 为 `39c775f`。移植分支累计领先 841 笔提交。GitHub Issues 和 Releases 均为空，既有任务以 [设计](DESIGN.md)、[实施计划](superpowers/plans/2026-12-12-sleepy-desktop-port.md) 和 [功能台账](parity-ledger.json) 为准。

目标是按 Android v1.1.0（`b356e2349`）的功能与交互适配 Windows 和 Linux。现有 Rust 工作区已有以下实现，验收进度见下文。

| 模块 | 已有代码 |
| --- | --- |
| `sleepy-core` | SQLite 数据层、课表模型、导入导出与备份格式 |
| `sleepy-glass` | 液态玻璃渲染、轮廓几何与 Android 对照用例 |
| `sleepy-jw` | 教务解析器、学校目录与协议夹具 |
| `sleepy-app` | egui/eframe 与 wgpu 应用宿主、窗口尺寸自适应、页面、悬浮小窗、wry 登录窗及桌面集成 |

Windows CI 使用 `windows-latest`，安装包形态为便携 ZIP，教务登录窗依赖 WebView2。Linux CI 使用 Ubuntu 22.04 容器，验证 DEB、AppImage 与 WebKitGTK/GTK 共存。Linux GUI CI 使用 Xvfb 和 llvmpipe，桌面会话中的 Wayland、输入法、通知服务、托盘与自启动仍需专项验证。Xvfb 容器的通知观察项返回 `org.freedesktop.Notifications` 服务缺失。

## 线上验证

### 基线提交 `454af3d`

同一提交触发的 [PR CI 51818726673](https://github.com/lingion/sleepy-desktop/actions/runs/51818726673) 和 [push CI 51818721695](https://github.com/lingion/sleepy-desktop/actions/runs/51818721695) 均为 5 个作业通过、3 个失败。下表的细项来自 PR 运行日志和产物列表。

| 作业 | 实际结果 |
| --- | --- |
| `commit-lint` | 通过 |
| `build-release` | Linux 和 Windows 均通过编译与打包，上传 `linux-deb-appimage` 与 `windows-portable` |
| `gui-smoke` | Windows 6 个、Linux 8 个冒烟用例通过，另有 Linux GTK 共存入口独立通过 |
| `fmt-clippy-test` | 两端均在 Clippy 因 `unnecessary_box_pin` 失败，全工作区测试尚未执行到 |
| `golden` | 截图成功，[产物](https://github.com/lingion/sleepy-desktop/actions/runs/51818726673/artifacts/17861102697)含 136 张 PNG。基线目录只有占位文件，比较返回 `no_baselines`，实际比较 0 张 |

[早期 PR CI 50424601478](https://github.com/lingion/sleepy-desktop/actions/runs/50424601478) 到达了全量测试。Linux 失败项是玻璃轮廓精度，Windows 失败项是学校目录换行转换。已有提交 `4d51a6b` 和 `f0b34da` 分别处理了这两个问题，修复后仍需在同一轮双平台全量测试中复验。PR 正文中的全量测试数字缺少当前提交的线上结果支撑。

### 本次改动

| Git 提交 | 目的 | 验证状态 |
| --- | --- | --- |
| `94107c9` | 在截图工具的 WGPU 初始化作用域内固定适配器与设备请求 future，解决远程 Clippy 报出的堆分配问题 | Git 差异检查通过，等待推送后由现有 CI 验证 |

### 2026 年 12 月 26 日恢复记录

本节记录 `3974f7f` 之后的一轮 CI 恢复。此前 5 个作业通过、3 个失败的基线已经消除，除 `golden` 以外的全部作业在线上通过。

| Git 提交 | 目的 | 对应运行 | 作业结果 |
| --- | --- | --- | --- |
| `3974f7f` | 给正方形轮廓对照用例中索引 17、90、112、123 的坐标设置 16 ULP 预算，解决 Linux 与 Windows 浮点库在对称坐标归一化上的差异 | [push 51952888613](https://github.com/lingion/sleepy-desktop/actions/runs/51952888613) 与 [PR 51952894460](https://github.com/lingion/sleepy-desktop/actions/runs/51952894460) | 两端 `commit-lint`、`fmt-clippy-test`、`build-release`、`gui-smoke` 共 7 个作业全部通过，`golden` 失败 |
| `c492ec2` | 让 golden 作业输出桌面截图与安卓参照的并排对照包，便于目检 | 同上 | 未改变作业结论 |
| `e5e9267` | 把 3974f7f 删掉的实测说明写回容差调用处，标明根因、运行号与实测数值 | [push 51955712487](https://github.com/lingion/sleepy-desktop/actions/runs/51955712487) 与 [PR 51955718012](https://github.com/lingion/sleepy-desktop/actions/runs/51955718012) | 两端 7 个作业全部通过，`golden` 失败 |
| `ab85303` | 记录本次恢复的提交、运行号与逐作业结论 | [push 51957812595](https://github.com/lingion/sleepy-desktop/actions/runs/51957812595) 与 [PR 51957816016](https://github.com/lingion/sleepy-desktop/actions/runs/51957816016) | 两端 7 个作业全部通过，`golden` 失败 |

三批六个运行中 `fmt-clippy-test` 的 Linux 与 Windows 均执行到全工作区测试并通过，`build-release` 上传 `linux-deb-appimage` 与 `windows-portable`，`gui-smoke` 在 Xvfb 与 Windows 桌面均通过。此前排在玻璃轮廓用例之后的测试二进制在这一轮完整跑过，没有再出现新的失败项。

`golden` 的失败原因是基线目录为空，比较脚本返回 `no_baselines`、比较 0 张。这是待截图评审后入库基线的已知状态，本轮不处理。仍待解决：基线图片尚未入库，严格比较模式下的实际比对数仍为 0。

### 2026 年 12 月 26 日基线入库记录

项目负责人批准将 PR #2（`feat/golden-real-scene`）并入 `feat/desktop-port`，并把该 PR 对应 CI 运行拍出的 136 张截图入库为 golden 基线。

| Git 提交 | 目的 | 对应运行 | 作业结果 |
| --- | --- | --- | --- |
| `49cdc6f`（快进并入，原 PR #2 三个提交 `4ee7fc4`/`cc5e511`/`49cdc6f`） | 把课表顶栏绘制等场景改走应用真实绘制路径，消除之前 golden 截图走的是占位渲染路径的问题；并入前对应 [PR CI 51963211566](https://github.com/lingion/sleepy-desktop/actions/runs/51963211566) 的非 golden 作业全部通过 | [push 51967688706](https://github.com/lingion/sleepy-desktop/actions/runs/51967688706) 与 [PR 51967693407](https://github.com/lingion/sleepy-desktop/actions/runs/51967693407) | 未等待（基线仍为空，`golden` 预期失败，本轮不消费其结果） |
| `a1d5884` | 入库运行 51963211566（headSha `49cdc6f`）产出的 136 张截图为 golden 基线；复制前用 sha256 核对下载目录与该运行产物逐字节一致 | [push 51967990430](https://github.com/lingion/sleepy-desktop/actions/runs/51967990430) 与 [PR 51967995842](https://github.com/lingion/sleepy-desktop/actions/runs/51967995842) | 两端 8 个作业全部通过，`golden` 比较 `{"total": 136, "failed": 0, "missing": 0}` |

基线入库后两轮运行（push 与 pull_request）的 `golden` 作业均一次性通过，136 张截图全部在容差范围内，没有出现跨平台渲染抖动导致的失败，因此未对 `tests/golden/tolerance_policy.json` 做任何调整。

已知局限：这批基线截图是在 xvfb+llvmpipe 离屏软渲染下产出，玻璃主题没有真实光学效果；部分截图逐字节重复；应用尚缺表头日期与节次卡片等功能。因此本批基线锁定的是当前渲染现状本身，不代表与 Android 端的一致性，双端像素级对照仍待后续批次。`tolerance_policy.json` 顶层 `status` 仍为 `proposal_pending_controller_adjudication`（该字段针对容差数值本身是否已经控制器裁决，与本次基线 PNG 入库是两件事，故未改动）。

## 恢复顺序

1. 在现有 PR 分支触发 CI，按提交 SHA 核对所有作业。先确认两端 Clippy 放行，再核对全工作区测试，尤其是此前的玻璃轮廓和学校目录失败项。以终态日志记录每轮结果。
2. 复用线上生成的 136 张截图，按场景和尺寸目检壳布局、导航与小窗，并用已有 Android 对照材料确认关键差异。评审通过的截图按原相对路径入库，使用现有严格比较模式验收，并核对比较数等于截图目标数。
3. 工作流全绿后，在远程环境继续验收从实际打包产物启动、导入导出、桌面文件关联、中文输入、Linux Wayland 和系统集成。教务长尾、Android 备份差异按现有台账追踪。

本轮本地只调查源码、Git 和 CI 日志并编辑文件。编译、全量测试、截图、打包和验证统一在线上 CI 进行。现有本地工作树、缓存和历史开发资料保留。
