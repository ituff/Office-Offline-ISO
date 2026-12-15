# 设计文档：Office LTSC 离线安装 ISO 制作工具

> 版本 1.0 · 2026-12-04 · 状态：设计定稿，尚未实现
>
> 配套文档：[开发计划](DEVELOPMENT.md)（阶段、任务、测试环境）；根目录 [agent.md](../agent.md)（给编码代理的项目约束）。

## 1. 背景与目标

### 1.1 现状

项目最初是一套"固定配置"的脚本，只能制作一种 ISO：Office LTSC 2024、仅 64 位、5 个产品、3 种语言。产品清单和语言清单写死在两处（旧版 `launcher/OfficeInstaller.cs` 和 `configs/download.xml`，已从仓库移除），安装时对每个产品各跑一次 `setup.exe /configure`，换一种组合就要改代码。

### 1.2 目标

把它改造成两个独立的程序：

- **制作端**（联网运行）：用户选择 LTSC 版本、build、架构、语言，以及要在安装界面里展示的产品；程序通过 Office Deployment Tool（ODT）下载安装文件，再把安装端程序、安装文件、ODT 和一份清单文件打成 ISO。
- **安装端**（在挂载的光盘里离线运行）：从清单文件读取本光盘的内容；用户选择产品、组件、主语言与附加语言包、架构，同意许可声明后一键安装；安装后可以填写 KMS 服务器地址和 GVLK 或 MAK 并执行激活。

### 1.3 v1.0 验收标准

1. 在制作端图形界面里不碰命令行，从零制作出"Office LTSC 2024 × 64 位和 32 位 × 中英日三语"的 ISO。
2. 该 ISO 在干净的 Windows 虚拟机里双击入口程序，选好内容并同意后，一次安装成功，全程断网。
3. 安装端不写死任何版本、产品或语言；换一份清单文件就换一套内容。
4. 安装端两个构建各自的体积小于 1 MB，启动时间小于 0.5 秒，除 Windows 自带组件外没有任何运行时依赖。
5. 激活功能能设置 KMS 服务器、安装 GVLK 或 MAK、执行激活并显示结果。
6. "关于"页显示二维码、版本号、项目地址和许可证。

## 2. 范围

| 范围内 | 范围外 |
|---|---|
| Office LTSC 2024、2021、2019 的批量授权版（渠道分别为 `PerpetualVL2024`、`PerpetualVL2021`、`PerpetualVL2019`） | Microsoft 365 订阅版、零售版、Mac 版 |
| 64 位和 32 位，一个 ISO 可同时包含两种 | ARM64 原生构建（ARM64 设备通过系统自带的 x64 模拟运行 64 位构建） |
| 任意语言组合，多选 | 一个 ISO 同时放多个 LTSC 版本（清单格式已预留扩展点，见 6.3） |
| 通过微软官方的 `ospp.vbs` 配置 KMS 服务器和产品密钥 | 任何形式的破解：第三方 KMS 仿真程序、内置服务器地址、绕过激活 |
| 十一种界面语言（简中、繁中、英、日、韩、德、法、西、葡、俄、意），跟随系统 | 界面内手动切换语言（跟随系统即可） |

## 3. 术语

| 术语 | 含义 |
|---|---|
| ODT | Office Deployment Tool，微软官方的 Office 部署工具，可执行文件名是 `setup.exe` |
| 即点即用（C2R） | Office 2019 及以后版本使用的安装技术，由 ODT 驱动 |
| 渠道（Channel） | 决定 Office 从哪条更新通道获取文件。LTSC 批量授权版用 `PerpetualVL<年份>` |
| build | Office 的具体版本号，形如 `16.0.17932.21140` |
| 清单（manifest） | ISO 根目录的 `manifest.xml`，描述本光盘包含什么 |
| GVLK | 通用批量许可密钥，微软公开，配合 KMS 或 Active Directory 激活使用 |
| MAK | 多次激活密钥，企业向微软购买，通过联网或电话激活 |
| KMS | 密钥管理服务，企业内网的批量激活服务器，默认端口 1688 |
| `ospp.vbs` | Office 自带的软件保护平台脚本，用于安装密钥、指定 KMS 服务器、执行激活 |
| 入口程序 | 光盘根目录的 `OfficeInstaller.exe`，`autorun.inf` 指向它 |

## 4. 总体架构

### 4.1 组成

全部用 Rust 实现，代码放在一个 Cargo 工作区里。

| 组件（crate） | 产物 | 职责 |
|---|---|---|
| `officeiso-core` | 库 | 目录数据、清单的生成与解析、ODT 配置 XML 生成、版本历史接口客户端、选择项校验规则。纯逻辑，不含 `unsafe` |
| `officeiso-iso` | 库 | 调用 Windows 自带的 IMAPI2 把目录树写成 UDF 格式的 ISO，带进度回调 |
| `officeiso-winui` | 库 | Win32 界面小框架：窗口、控件、布局、字体、高分屏缩放、字符串表、后台任务向界面回传 |
| `officeiso-installer` | `OfficeInstaller.exe`（32 位）、`OfficeInstaller64.exe`（64 位） | 安装端。两个构建共用同一份源码 |
| `officeiso-builder` | `OfficeIsoBuilder.exe`（64 位） | 制作端。编译时把安装端的两个程序、图标和许可证文本嵌进自身 |

### 4.2 依赖关系

```
officeiso-builder（制作端） ──┐                      ┌─ officeiso-winui ─┐
                              ├─ officeiso-core ────┤                   ├─ windows（Win32 与 COM）
officeiso-installer（安装端）─┘        ↑             └─ officeiso-iso ──┘
                                 清单 / XML / 目录数据
```

安装端只依赖 `core` 和 `winui`，不依赖网络、XML 解析之外的任何重型库，这是它体积小的原因。

### 4.3 数据流

```
制作端                         ISO 内容                                   安装端
BuildSpec ─→ ODT /download ─→ Office/Data ─┐
             （写入缓存）                   ├─→ manifest.xml ─→ 读取 ─→ InstallSpec
安装端程序 ────────────────────────────────┘   安装端程序         │
                                              setup.exe         ├─→ install.xml ─→ ODT /configure
                                                                └─→ ospp.vbs（激活）
```

核心约定只有一条：**清单文件是安装端唯一的数据来源**。安装端程序里没有任何版本专属的知识，产品、组件、语言、GVLK 全部由制作端在打包时写进清单。

## 5. ISO 布局与入口规则

```
<卷标>\
├── autorun.inf              open=OfficeInstaller.exe
├── Office.ico
├── OfficeInstaller.exe      32 位构建，通用入口
├── OfficeInstaller64.exe    64 位构建
├── manifest.xml             清单
├── LICENSE.txt              GPL-3.0 许可证全文
├── setup.exe                ODT（微软原版，未修改）
└── Office\
    └── Data\
        ├── v64.cab、v64_<build>.cab        64 位的引导文件（包含 64 位时才有）
        ├── v32.cab、v32_<build>.cab        32 位的引导文件（包含 32 位时才有）
        └── <build>\                        两种架构的文件放在同一个版本目录里
            ├── i640.cab、i632.cab、stream.x64.*.dat、stream.x86.*.dat 等
```

以上是两种架构都包含时的完整形态。32 位部分的文件名是按 64 位的命名规律推出来的，以任务 0.1 的实际下载结果为准。

入口规则：

- **R1** `OfficeInstaller.exe` 永远是 32 位构建，`autorun.inf` 指向它。原因是 32 位程序在 32 位和 64 位 Windows 上都能启动，而 64 位程序在 32 位系统上无法启动。
- **R2** 32 位构建启动后，如果发现系统是 64 位且同目录存在 `OfficeInstaller64.exe`，就以相同的工作目录和参数启动它，然后自己退出。此时进程已经过用户账户控制提升，子进程继承权限，不会弹出第二次确认。转交失败时它自己继续以 32 位模式运行。
- **R3** 两个构建功能完全对等。32 位构建访问 64 位注册表视图（`KEY_WOW64_64KEY`）、系统目录（`Sysnative`）和程序目录（`ProgramW6432`）时必须显式处理重定向，相关代码集中在一个系统信息模块里。
- **R4** 卷标默认是 `OLTSC<年份>`，例如 `OLTSC2024`，不超过 11 个字符。
- **R5** 双击盘符能否自动启动取决于各版本 Windows 的自动播放策略，所以根目录始终保留可见的入口程序作为保底。各系统的实际表现见开发计划的任务 0.7。

## 6. 清单文件 manifest.xml

### 6.1 作用

制作端每次打包都生成一份清单，说明本光盘的 LTSC 版本、build、架构、语言，以及安装界面要展示的产品和组件。安装端启动时读取它，据此生成界面。

### 6.2 格式示例

```xml
<?xml version="1.0" encoding="utf-8"?>
<OfficeIsoManifest schema="1">
  <BuiltBy tool="OfficeIsoBuilder" version="1.0.0" at="2026-12-10T20:30:00+08:00" />
  <Office ltsc="2024" channel="PerpetualVL2024" build="16.0.17932.21140"
          source="." odtVersion="16.0.20527.20150">
    <Architectures>
      <Arch id="x64" />
      <Arch id="x86" />
    </Architectures>
    <Languages>
      <Language id="zh-cn">
        <Name lang="zh">中文（简体）</Name>
        <Name lang="en">Chinese (Simplified)</Name>
        <Name lang="ja">中国語（簡体字）</Name>
      </Language>
      <Language id="en-us"><!-- 同上 --></Language>
    </Languages>
    <Products>
      <Product id="ProPlus2024Volume" gvlk="XJ2XN-FW8RK-P4HMP-DKDBV-GCVGB" default="true">
        <Name lang="zh">Office LTSC 专业增强版 2024</Name>
        <Name lang="en">Office LTSC Professional Plus 2024</Name>
        <Name lang="ja">Office LTSC プロフェッショナル プラス 2024</Name>
        <Components>
          <Component id="Word" default="true"><Name lang="zh">Word</Name><!-- en、ja 同理 --></Component>
          <Component id="Access" default="true"><!-- ... --></Component>
          <Component id="Lync" default="false"><Name lang="zh">Skype for Business</Name><!-- ... --></Component>
        </Components>
      </Product>
      <Product id="VisioPro2024Volume" gvlk="B7TN8-FJ8V3-7QYCP-HQPMV-YY89G" default="false">
        <Name lang="zh">Visio LTSC 专业版 2024</Name><!-- ... -->
        <UnsupportedLanguages>
          <Language id="en-gb" />
          <Language id="fr-ca" />
          <Language id="es-mx" />
        </UnsupportedLanguages>
      </Product>
    </Products>
  </Office>
</OfficeIsoManifest>
```

### 6.3 字段说明

| 元素或属性 | 必填 | 说明 |
|---|---|---|
| `schema` | 是 | 清单格式版本，当前为 `1`。安装端遇到比自己认识的范围更大的数字时，提示"安装界面程序过旧，请用新版制作端重新制作"后退出 |
| `BuiltBy` | 是 | 制作端名称、版本、制作时间，显示在"关于"页 |
| `Office@ltsc` | 是 | 年份，如 `2024` |
| `Office@channel` | 是 | 渠道名，写入安装配置 |
| `Office@build` | 是 | 本光盘的 build，写入安装配置的 `Version` |
| `Office@source` | 是 | ODT 所在目录，相对 ISO 根目录。单个版本时为 `.`。将来一盘多版本时每个版本指向各自的子目录 |
| `Office@odtVersion` | 是 | 打包时使用的 ODT 版本 |
| `Architectures/Arch@id` | 是 | `x64` 或 `x86`，至少一个 |
| `Languages/Language@id` | 是 | 语言标记，如 `zh-cn`。出现顺序即安装界面的显示顺序 |
| `Name@lang` | 是 | 界面语言代码：`zh`、`en`、`ja`。找不到当前界面语言时回退到 `en` |
| `Products/Product@id` | 是 | ODT 产品 ID。出现顺序即显示顺序 |
| `Product@gvlk` | 否 | 该产品的 GVLK，激活时供用户选择 |
| `Product@default` | 否 | 安装界面里是否默认勾选，默认 `false` |
| `Component@id` | 产品有组件时必填 | 与 ODT 的 `ExcludeApp` 标识相同，如 `Access`、`Lync` |
| `Component@default` | 否 | 该组件是否默认安装，默认 `true` |
| `UnsupportedLanguages` | 否 | 该产品不支持的语言。Visio 和 Project 不支持 `en-gb`、`fr-ca`、`es-mx` |

### 6.4 扩展点

- 新增界面语言只需增加对应的 `Name` 元素。
- 一个 ISO 放多个 LTSC 版本时，把 `Office` 元素扩展为多个，各自用 `source` 指向子目录，并在顶层增加一个版本列表供用户先选版本。

## 7. 目录数据

目录数据放在 `officeiso-core`，制作端用它生成清单和下载配置。

### 7.1 LTSC 版本

| 年份 | 渠道 | 支持状态 | 版本历史接口可选的 build 数 |
|---|---|---|---|
| 2024 | `PerpetualVL2024` | 在支持期内 | 15 |
| 2021 | `PerpetualVL2021` | 五年主流支持，没有扩展支持，按发布时间推算已于 2026 年 10 月到期（确切日期未核实） | 1 |
| 2019 | `PerpetualVL2019` | 2025 年 10 月 14 日停止支持 | 1 |

界面在 2021 和 2019 旁标注支持状态，默认选中 2024。

### 7.2 产品

每个版本提供 6 个批量授权套件：

| 产品 | 2024 的产品 ID | 默认勾选 |
|---|---|---|
| Office LTSC 专业增强版 | `ProPlus2024Volume` | 是 |
| Office LTSC 标准版 | `Standard2024Volume` | 否 |
| Visio LTSC 专业版 | `VisioPro2024Volume` | 否 |
| Visio LTSC 标准版 | `VisioStd2024Volume` | 否 |
| Project 专业版 | `ProjectPro2024Volume` | 否 |
| Project 标准版 | `ProjectStd2024Volume` | 否 |

2021 的产品 ID 把 `2024` 换成 `2021`，已对照官方页面核实。2019 按同样规则命名，尚未核实，由任务 0.9 确认。

每个产品记录：产品 ID、所属系列（Office、Visio、Project）、三种界面语言下的名称、组件清单、GVLK、不支持的语言。

### 7.3 组件

组件清单按版本和产品区分，`id` 直接对应 ODT 的 `ExcludeApp` 标识。

| 版本与产品 | 默认安装的组件 | 默认不安装的组件 | 状态 |
|---|---|---|---|
| 2024 专业增强版 | Word、Excel、PowerPoint、Outlook、OneNote、Access | Skype for Business（`Lync`） | 已对照官方文档 |
| 2024 标准版 | Word、Excel、PowerPoint、Outlook、OneNote | 无 | 待任务 0.10 确认 |
| 2021 专业增强版 | Word、Excel、PowerPoint、Outlook、OneNote、Access、Publisher、Skype for Business | Teams（可选，默认不装） | **2026-12-07 VM 装机实测一致** |
| 2019 专业增强版 | Word、Excel、PowerPoint、Outlook、OneNote、Access、Publisher、Skype for Business | 无 | **2026-12-07 VM 装机实测一致** |
| Visio、Project | 没有可选组件 | 无 | |

Office LTSC 2024 不含 Publisher，这是它和 2021 的主要差别。

### 7.4 语言

语言表取自微软官方文档，约 100 种。每项记录语言标记、英文名称、本地文名称、中文名称、日文名称，以及是否支持 Visio 和 Project。`en-gb`、`fr-ca`、`es-mx` 三种标为不支持。

### 7.5 GVLK

三个版本所有产品的 GVLK 都取自微软官方的 GVLK 页面，写入清单供激活界面使用。这些密钥是公开的，只对拥有合法 KMS 主机的组织有意义。

## 8. 制作端

### 8.1 页面流程

1. **欢迎页**：环境自检结果（网络、输出磁盘剩余、缓存占用、ODT 版本），缓存目录设置与"浏览"按钮。
2. **版本页**：LTSC 版本单选；build 下拉框（默认"最新"，展开后列出该渠道全部历史 build 和发布日期）；架构多选（64 位、32 位）。
3. **产品页**：6 个产品的复选框，决定安装界面里展示哪些产品；每个产品可设置是否默认勾选。页面明确提示：勾选不影响 ISO 体积。
4. **语言页**：带复选框的语言列表（全部 95 种）、搜索框、常用预设按钮（简中、繁中、English、日本語、中英日），右侧是"已选语言"列表，可上移、下移、移除，第一项即 Office 界面语言。`en-gb`、`fr-ca`、`es-mx` 标注"Visio 和 Project 不支持"。
5. **输出页**：卷标、输出目录、文件名，并实时显示解析后的完整文件名。
6. **摘要页**：表格列出全部选择，显示体积估算，"开始制作"按钮。
7. **进度页**：7 个步骤（获取 ODT、解析 build、下载安装文件、暂存文件、生成清单、写入 ISO、计算 SHA-256），每步有状态图标（未开始、进行中、完成、失败），下方是进度条（总量未知时为往返滑动），再下方是可滚动的日志框，"取消制作"按钮。
8. **完成页**：ISO 路径、大小、SHA-256；按钮：打开所在文件夹、复制校验值、再制作一个。
9. **关于页**：二维码、版本号、项目地址、许可证。

### 8.2 输入模型

| 字段 | 取值 | 说明 |
|---|---|---|
| LTSC 版本 | 2024、2021、2019 | 单选 |
| build | 最新，或指定的版本号 | 默认最新 |
| 架构 | 64 位、32 位 | 至少一个 |
| 产品 | 6 个产品的子集 | 决定安装界面里展示什么，不影响体积 |
| 语言 | 语言表的子集 | 至少一个 |
| 卷标 | 字符串 | 默认 `OLTSC<年份>` |
| 输出目录与文件名 | 路径 | 默认 `Office_LTSC_<年份>_<架构>_<语言数>langs_<build>.iso` |

### 8.3 获取 ODT

- 官方直链是 `https://officecdn.microsoft.com/pr/wsus/setup.exe`，指向最新版。微软要求始终使用最新版 ODT。
- 下载后用 Windows 的 Authenticode 机制校验数字签名，签发者必须是微软公司，校验不通过则拒绝使用。
- 读取文件版本号并缓存。再次运行时先发 HEAD 请求，文件有变化才重新下载。
- 网络不可用时使用已缓存的版本；一次都没有缓存过则报错，并允许用户手动指定本地的 ODT 文件（同样校验签名）。

### 8.4 版本信息

- 调用 `https://clients.config.office.net/releases/v1.0/OfficeReleases`，按渠道名找到对应的版本列表，包含每个 build 的版本号和发布日期。
- **2026-12-04 实测：接口把 ODT 渠道名放在 `channelId` 字段里**（`PerpetualVL2024`/`PerpetualVL2021`/`PerpetualVL2019`），而展示字段 `channel` 对三个 LTSC 渠道分别显示为 `LTSB2024`/`LTSB2021`/`LTSB`。匹配必须用 `channelId`（展示名作回退）。每个 build 的字段是 `legacyVersion` 和 `availabilityDate`。2024 渠道返回 15 个 build，2021 和 2019 各 1 个，与 7.1 的表格一致。
- 这是未正式文档化的接口。请求失败时降级为"只提供最新"，下载配置里不写 `Version`。
- 实现说明：接口客户端在 `officeiso-core` 的 `release` 模块，由 `release-api` cargo feature 控制（默认关闭）。只有制作端开启；安装端编译时不引入任何网络代码。

### 8.5 下载

每个架构生成一份下载配置，各执行一次 `setup.exe /download`。微软明确要求 32 位和 64 位分开下载。

```xml
<Configuration>
  <Add OfficeClientEdition="64" Channel="PerpetualVL2024" Version="16.0.17932.21140"
       SourcePath="<缓存目录>\PerpetualVL2024\16.0.17932.21140\x64">
    <Product ID="ProPlus2024Volume">
      <Language ID="zh-cn" />
      <Language ID="en-us" />
    </Product>
    <!-- 其余所选产品同样列出，保证产品专属的语言资源都被下载 -->
  </Add>
  <Display Level="None" />
</Configuration>
```

- 所有批量授权产品的核心文件都在同一个文件里（`stream.<架构>.x-none.dat`），所以体积只由"版本 × 架构 × 语言"决定。
- 下载过程静默执行。制作端每 0.5 秒统计一次缓存目录的字节数，显示已下载量、速度和正在写入的文件。总量未知时进度条为不确定状态；同一组合以前下载过则显示百分比。
- 取消时结束 ODT 进程树。ODT 往已有同一版本的目录下载时只补缺失的文件，所以重试和续传就是重新执行同一条命令。
- 进度和退出码的细节由任务 0.6 确认。

### 8.6 缓存

```
<缓存目录>\
├── odt\setup.exe                                  ODT
├── cache\<渠道>\<build>\<x64 或 x86>\Office\Data\   每个架构一个标准的 ODT 目录
├── staging\<构建编号>\                             暂存目录，出盘后删除
└── logs\
```

- 默认位置是 `%LOCALAPPDATA%\OfficeIsoBuilder`，可以改到其他磁盘。
- 缓存按"渠道、build、架构"分别存放，任何组合都能单独复用，重复制作时只下载缺的部分。
- 微软每月发布新 build，旧 build 的缓存不会被自动删除。欢迎页「缓存占用」行提供「清理缓存」按钮：一键删除缓存根目录下的 `cache`、`staging`、`odt`、`logs` 四个子目录，并显示释放的字节数；根目录下的其他文件（如 `updates`、用户自放文件）不动。缓存目录本身保留。

### 8.7 暂存与打包

1. 新建暂存目录。
2. 写入 `setup.exe`（来自缓存）、两个安装端程序、`Office.ico`、`LICENSE.txt`（都嵌在制作端程序里）、`manifest.xml`、`autorun.inf`。
3. 把所选架构的 `Office\Data` 内容链接进暂存目录，两种架构合并到同一个 `<build>` 目录。文件名自带架构标识，不会冲突。
4. 从暂存目录生成 ISO，文件系统为 UDF。
5. 删除暂存目录。

第 3 步使用 NTFS 硬链接，不复制数据、不额外占空间；缓存目录和暂存目录在同一卷上，跨卷或链接失败时退回复制。

两种架构的文件放进同一个目录后，安装端只靠 `OfficeClientEdition` 选择其一。这一点由任务 0.1 验证。

### 8.8 输出

- ISO 文件。
- 同名的 `.sha256` 文件，格式与现有成品一致：`<哈希> *<文件名>`。
- 本次制作的日志文件。

### 8.9 状态与取消

制作过程的状态依次是：空闲、获取 ODT、解析 build、下载（逐个架构）、暂存、写 ISO、计算校验值、完成。任何一步失败进入失败状态并保留日志。

- 下载阶段取消：结束 ODT 进程，已下载完的文件保留在缓存里。
- 写 ISO 阶段取消：删除未写完的 ISO 文件。
- 开始写 ISO 之前检查目标磁盘的剩余空间，不足则提示。

### 8.10 自动更新（1.0 新增）

- **版本来源**：GitHub 仓库 `ituff/Office-Offline-ISO` 的 Releases。优先请求 `GET /repos/ituff/Office-Offline-ISO/releases?per_page=10`；API 被限流或不可用时依次尝试经 `jscdn.msone.top` 代理的 API、直接访问 `releases.atom`、代理访问 Atom。解析后取语义版本最高的**正式版**（无正式版时才回退到预发布），与当前程序版本（`CARGO_PKG_VERSION`）按 `major.minor.patch` 比较。
- **入口**：主窗口页脚「检查更新」按钮（启动时后台检查一次，发现新版本后按钮文案变为「发现新版本 x.y.z」）；关于窗口里的「检查更新」按钮。两者都打开独立的更新窗口。
- **下载**：资源名固定为 `OfficeIsoBuilder.exe`。默认使用镜像前缀 `https://jscdn.msone.top/<原始 GitHub URL>` 加速，可在窗口内取消勾选；主线路失败时自动回退另一条线路。界面文案只写「镜像」，不显示镜像域名（1.1 起）。下载到 `%LOCALAPPDATA%\OfficeIsoBuilder\updates\OfficeIsoBuilder-<版本>.exe`，流式写入 `.part` 后改名。
- **校验**：下载完成后读取同一 Release 的 `SHA256SUMS.txt`（同样支持代理/直连回退），比对 `OfficeIsoBuilder.exe` 的 SHA-256；不一致则删除文件并报错，取不到校验文件时提示未校验但允许继续。
- **安装**：把当前可执行文件复制为 `updates\updater-helper.exe`，以 `--apply-update <新文件> <目标文件>` 启动后退出当前进程；助手循环等待旧进程释放目标文件（最长 90 秒），复制替换并重新启动新版本。目标目录不可写时弹出错误对话框，提示手动运行已下载文件。

## 9. 安装端

### 9.1 启动流程

1. 两个构建的程序清单都声明需要管理员权限，启动时由系统弹出用户账户控制确认。
2. 32 位构建按 R2 判断是否转交给 64 位构建。
3. 读取程序所在目录的 `manifest.xml`，校验 `schema`。文件缺失或损坏时显示说明后退出。
4. 把工作目录设为程序所在目录，初始化日志。
5. 执行环境检测，显示主窗口。

临时文件和日志写到 `%TEMP%\OfficeIsoInstaller\<运行编号>\`，因为光盘是只读的。

### 9.2 环境检测

| 检测项 | 方法 | 用途 |
|---|---|---|
| 系统位数，含 ARM64 | `GetNativeSystemInfo` | 架构的默认值；ARM64 设备只允许 64 位 |
| 是否 64 位系统 | `IsWow64Process2` | 32 位构建判断是否转交 |
| 已安装的即点即用 Office | 注册表 `HKLM\SOFTWARE\Microsoft\Office\ClickToRun\Configuration` 的 64 位视图 | 锁定位数；提示已有产品 |
| 旧版 MSI 方式安装的 Office | Windows Installer 的产品枚举 | 建议勾选"移除旧版" |
| 正在运行的 Office 程序 | 进程名 | 提示先关闭 |
| 系统盘可用空间 | `GetDiskFreeSpaceEx` | 低于 10 GB 时警告 |
| `ospp.vbs` 的位置 | 安装完成后按 Office 位数探测 | 激活 |

已安装 Office 的具体注册表值由任务 0.11 核实。

### 9.3 页面流程

主窗口的前五步是一个向导，底部是"上一步""关于"和"下一步"（最后一步是"一键安装"）；后两个是安装过程和结果。页头的步骤条按"产品、组件、语言、架构、确认"编号，已完成、当前、未到三态用不同颜色区分。

1. **环境检测**：系统位数、已装 Office（产品 ID、版本、位数）、正在运行的 Office 程序、系统盘剩余、光盘内容（LTSC 年份、build、渠道）；检测到 MSI 版 Office 时追加一条提醒。
2. **产品**：清单里的产品复选框。Visio 和 Project 的说明里注明没有可选组件。
3. **组件**：每选中一个 Office 套件，显示它的组件复选框（两列排布）。
4. **语言**：主语言下拉框，决定 Office 的界面语言；附加语言用带复选框的列表，可多选。
5. **架构与选项**：架构单选，已装 Office 时自动锁定并标注"已锁定"；"可选项"里是"移除旧版 MSI 方式安装的 Office"和"安装前关闭正在运行的 Office 程序"。
6. **确认**：左侧摘要卡片；右侧"激活设置（可选）"卡片：KMS 服务器、端口（默认 1688）、"使用光盘内置 GVLK"复选框（默认勾选）与 MAK 输入框（未勾选时才可输入）；左下是许可声明和"我已阅读并同意"复选框，勾选后右下角"一键安装"按钮才可用。
7. **安装中**：状态文字和不确定态进度条；窗口不能重复触发安装。
8. **完成**：成功或失败、退出码、日志路径、"打开日志"；下方是激活区：`ospp.vbs` 的原始输出、"查看许可证状态""清除 KMS 设置"。

"关于"是独立窗口，可随时打开。

### 9.4 默认值

| 项目 | 默认值 |
|---|---|
| 产品 | 清单里 `default="true"` 的产品 |
| 组件 | 清单里 `default="true"` 的组件 |
| 主语言 | 系统界面语言在光盘语言列表里的对应项；没有则取列表第一项 |
| 附加语言 | 不选 |
| 架构 | 已装 Office 时与其一致；否则 64 位系统选 64 位，32 位系统选 32 位 |
| 界面语言 | 系统界面语言以 `zh` 开头用中文，`ja` 开头用日文，其余用英文；可随时切换 |

### 9.5 校验规则

| 编号 | 规则 | 触发时机 |
|---|---|---|
| V1 | 至少选择一个产品 | 进入第 2 步之前 |
| V2 | 每个 Office 套件至少保留一个组件 | 进入第 3 步之前 |
| V3 | 必须指定主语言 | 进入第 4 步之前 |
| V4 | 选了 Visio 或 Project 时，语言列表里不能只有它不支持的语言 | 进入第 4 步之前 |
| V5 | 架构固定为唯一可用的值：已装 Office 时与其位数一致；ARM64 设备只能选 64 位；光盘只含一种架构时只能是它 | 进入第 4 步时自动处理并说明原因 |
| V6 | 填了 KMS 服务器时端口必须是 1 到 65535 的整数 | 点击"一键安装"之前 |
| V7 | 密钥格式为 25 个字符，五组五字符 | 点击"一键安装"之前 |
| V8 | 选择 GVLK 方式时必须填写 KMS 服务器；选择 MAK 方式时不需要 | 点击"一键安装"之前 |
| V9 | 未勾选"我已阅读并同意"时"一键安装"按钮不可用 | 实时 |

### 9.6 安装配置的生成

一次安装只生成一份配置，调用一次 `setup.exe /configure`，装完全部所选产品。现在的方式是对每个产品各调用一次。

```xml
<Configuration>
  <Add OfficeClientEdition="64" Channel="PerpetualVL2024" Version="16.0.17932.21140" SourcePath="E:\">
    <Product ID="ProPlus2024Volume">
      <Language ID="zh-cn" />
      <Language ID="en-us" />
      <ExcludeApp ID="Access" />
    </Product>
    <Product ID="VisioPro2024Volume">
      <Language ID="zh-cn" />
    </Product>
  </Add>
  <RemoveMSI />
  <Display Level="Full" AcceptEULA="TRUE" />
  <Property Name="FORCEAPPSHUTDOWN" Value="TRUE" />
</Configuration>
```

生成规则：

- `OfficeClientEdition`、`Channel`、`Version`、`SourcePath` 取自清单和用户选择。显式写出 `SourcePath`，沿用 2026 年 9 月那次修复，避免以管理员身份运行时回退到联网下载。
- 产品按清单顺序列出。
- 每个产品的语言列表：主语言在前，其后是附加语言。Visio 和 Project 去掉它不支持的语言。
- 未勾选的组件写成 `ExcludeApp`。
- `<RemoveMSI />` 和 `FORCEAPPSHUTDOWN` 只在用户勾选对应选项时写入。
- `Display Level` 固定为 `Full`，安装过程中显示 Office 自带的安装界面。静默安装加自绘进度列为后续演进。

### 9.7 执行与结果

- 配置文件写到临时目录，命令是 `"<SourcePath>\setup.exe" /configure "<配置文件>"`，工作目录是 `SourcePath`。
- 退出码为 0 视为成功。其他退出码进入失败页，显示退出码、可能原因和日志路径。退出码对照表从任务 0.6 和阶段 4 的测试中积累。
- 安装过程中安装端的窗口显示"Office 安装程序正在运行"，不允许重复触发。

### 9.8 激活

激活功能只调用 Office 自带的 `ospp.vbs`，不包含其他任何激活手段。

`ospp.vbs` 的位置按候选顺序探测（2026-12-07 实测：C2R 装出的是**无 root 前缀**的 `C:\Program Files\Microsoft Office\Office16\ospp.vbs`）：`<Program 文件>\Microsoft Office\Office16\ospp.vbs` → `<Program 文件>\Microsoft Office\root\Office16\ospp.vbs`（x86 变体用 `Program Files (x86)`）。64 位 Office 在 `Program Files` 下，装在 64 位系统上的 32 位 Office 在 `Program Files (x86)` 下。32 位构建在 64 位系统上通过 `ProgramW6432` 取得 64 位的程序目录。

| 界面元素 | 对应命令 |
|---|---|
| KMS 服务器地址 | `cscript //nologo ospp.vbs /sethst:<主机>` |
| 端口（默认 1688） | 端口不是 1688 时执行 `/setprt:<端口>` |
| 密钥：从 GVLK 列表按产品选择，或手输 MAK | 每个密钥执行一次 `/inpkey:<密钥>` |
| "激活"按钮 | `/act` |
| "查看许可证状态"按钮 | `/dstatusall` |
| "清除 KMS 设置"按钮 | `/remhst` |

- 执行顺序：安装密钥、设置 KMS 服务器、激活、查询状态。
- 输出按系统的控制台代码页解码后原样显示在日志框里，并解析出"已授权"状态或错误码。常见错误码附一句说明，例如 `0xC004F074` 表示联系不到 KMS 服务器。
- **实测修正（2026-12-07）**：ODT 装出的批量授权版**不预装任何密钥**（`/dstatusall` 报 "No installed product keys detected"），所以激活序列默认包含 `/inpkey`（从清单里的 GVLK 按产品选择）；手输 MAK 时不装 GVLK。
- `/dstatusall` 会列出许可库里全部 SKU 条目，无密钥的条目报 `UNLICENSED / 0xC004F014`；判断产品是否激活需按产品名过滤出 `---LICENSED---` 条目（实测三产品激活后即 3 条 LICENSED + 11 条无密钥 SKU 的 UNLICENSED）。
- KMS 服务器一栏默认为空，界面上说明这是用户所在组织的 KMS 服务器。产品和面向用户的文档里不出现任何具体的服务器地址。
- 密钥和服务器地址只在本次运行中使用，不写入任何持久化位置。`ospp.vbs` 本身会把服务器写进注册表，这是它的标准行为，"清除 KMS 设置"可以撤销。

### 9.9 "关于"页

- 二维码图片（沿用现有的 `qr.jpg`，编译进程序）。
- 安装端版本号和构建日期，取自程序的版本资源。
- 本光盘的信息：LTSC 版本、build、制作时间、制作端版本，取自清单。
- 项目地址 `https://github.com/ituff/Office-Offline-ISO`，可点击打开。
- 许可证：GPL-3.0，附"查看许可证全文"按钮，打开光盘根目录的 `LICENSE.txt`。

### 9.10 界面语言、缩放与可用性

- 界面语言十一种：简体中文、繁體中文、English、日本語、한국어、Deutsch、Français、Español、Português、Русский、Italiano。按 `GetUserDefaultUILanguage` 的主语言 id 自动选择，中文再按子语言分简繁（台湾/香港/澳门取繁体）；`OFFICEISO_UI_LANG` 只用于 QA 覆盖。
- 中文、英文、日文三语在调用点内联（`loc(language, zh, en, ja)`），因为这三语短且稳定，写在代码里比查表好读。其余八种放在 `officeiso-core/src/i18n`，以**英文原文为键**：`loc` 只把英文串交给表，命中就取该语言的列，没命中就回退英文。加一种语言＝表里加一列，192 个调用点一行都不用改。
- 表按英文串排序后二分查找，`tables_are_sorted_and_unique` 守住顺序，`translations_cover_the_ui_table` 守住"不能悄悄丢行"。空单元格表示与英文相同（`ISO`、`ODT`、产品名）。
- **ISO 清单仍是三语**（`UiLanguage::MANIFEST`）：`<Name lang>` 只写 zh/en/ja，因为 Office 产品名只有这三种官方译名，而且旧版安装端只解析这三种。UI 语言变多不影响光盘格式。目录/清单里的名称在繁体界面下回退到简体，在其它语言下回退到英文。
- 字体使用 Windows 自己的界面字体。在本机实测是 Microsoft YaHei UI，中日韩英俄都能正确显示。
- 程序清单声明按显示器感知的缩放（PerMonitorV2）。布局按 96 DPI 设计，运行时乘以窗口的缩放系数。
- 版式按"最长的译文"留余量：德语、俄语、法语普遍比英文长 30%～40%，确认页的主按钮因此从 140 px 放宽到 184 px（`Installer maintenant` 20 个字符）；勾选框标签超宽时缩短措辞而不是加宽控件。
- 全部使用系统原生控件，Tab 键顺序、输入法、屏幕阅读器等辅助功能由系统提供。

### 9.11 日志

每次运行写一个日志文件，记录环境检测结果、生成的安装配置、ODT 的退出码、`ospp.vbs` 的原始输出。完成页提供"打开日志"按钮。

## 10. 界面框架与 ISO 模块

### 10.1 `officeiso-winui`

对 Win32 的薄封装，把 `unsafe` 限制在这个 crate 里。两个程序共用同一套视觉语言，改一处两边同时生效。

- **主题（`theme`）**：颜色、圆角、页边距、按钮高度集中在 `theme.rs`。底色 `#F4F5F7`、卡片 `#FFFFFF`、主色 `#2563EB`、正文 `#101828`、次要文字 `#667085`。文字按语义分角色（标题、副标题、正文、弱化、小字、成功、危险、等宽、链接），角色决定字体和颜色，页面只写角色不写颜色。
- **页头**：左侧 4 px 主色竖条 + 标题 + 一行副标题 + 编号步骤条。步骤条有三态：已完成是浅主色圆底 + 主色数字，当前步是主色实心圆 + 白色数字，未到是描边圆 + 灰色数字。
- **卡片**：页面内容放在圆角白卡片里，卡片由窗口在 `WM_PAINT` 中绘制，控件浮在卡片上。同一页面内卡片高度统一，尾注固定在卡片底部，翻页时卡片上沿不跳动。
- **控件**：标签、按钮、复选框、单选按钮、分组框、单行和多行输入框（含只读）、下拉框、普通列表、带复选框的列表、进度条、超链接、图片。按钮和进度条都是自绘（`BS_OWNERDRAW` + `WM_DRAWITEM`），按钮分主按钮、次按钮、禁用三套样式。
- **单选组**：`Window::select_radio` 先清掉同组其他单选再勾选目标，不靠 `BM_CLICK`。`BS_AUTORADIOBUTTON` 对 `BM_SETCHECK(BST_UNCHECKED)` 不生效，代码里"取消另一个"的写法会留下两个勾，且点击会触发页面的重绘回调，初始化时点一次就可能递归。
- **控件 id**：同一页面内 id 必须唯一，`add_control` 在 debug 构建里断言重复 id——`control(id)` 只返回第一个匹配项，重号会让页面悄悄操作错控件。
- **重绘模型**：窗口用内存 DC 双缓冲，一次 `BitBlt` 覆盖整个客户区，因此会把子控件一起盖掉。`WM_PAINT` 结束后必须对每个子控件发 `RedrawWindow(RDW_INVALIDATE | RDW_UPDATENOW | RDW_NOERASE)`，否则按钮和输入框会整块消失（2026-12-07 修复）。标签用 `NULL_BRUSH` 作为背景刷保持透明，只读和禁用控件才填底色。
- **缩放**：程序清单声明 PerMonitorV2，`px(value, dpi) = (value*dpi + 48) / 96` 把逻辑坐标换算成物理像素；`WM_DPICHANGED` 时重建字体、按建议矩形调整窗口并重排控件。
- **窗口位置**：`Window::new` 按客户区反推外框尺寸后，用 `GetMonitorInfoW` 取工作区并居中，外框超过工作区时按工作区收窄。不能交给 `CW_USEDEFAULT`——窗口管理器每次启动都会往下漂一点，1024×768 上第 2 页起底部的「上一步/下一步」整行就落到任务栏下面，用户点不到（2026-12-08 修复）。客户区被压缩时，`footer_y()` 把按钮行上移、`card()` 同步收卡片高度，两者都以 `client_height()` 为准，660 时取原设计值。
- **字符串表**：zh/en/ja 内联，其余八种走 `officeiso-core::i18n`（以英文原文为键，缺行回退英文）；后台任务在工作线程执行，通过窗口消息把进度和结果传回界面线程。
- **图标**：`assets/officeiso.ico`（16～256 共 9 档，PNG 负载）用 `include_bytes!` 编进二进制，`icon::apply` 按 ICO 目录逐条 `CreateIconFromResourceEx`，再按系统度量（`SM_CXSMICON` / `SM_CXICON`）挑最接近的两档发 `WM_SETICON`，标题栏、任务栏和 Alt+Tab 一起生效。图标由 `scripts/make-icon.py` 逐尺寸单独绘制生成（不是从 256 缩放），换图改脚本重跑即可。
- **验收钩子**：`OFFICEISO_START_PAGE` 直接打开指定页，`OFFICEISO_DPI` 覆盖缩放比例，两者只在 QA 截图时使用，正式运行不受影响。

### 10.2 `officeiso-iso`

- 接口：新建镜像（卷标）、加入目录树、写到文件（带进度回调）。
- 实现调用 Windows 自带的 IMAPI2，文件系统为 UDF，出盘参数沿用旧版实测结果（旧 `IsoBuilder.cs` 已从仓库移除）。
- 2026 年 12 月 4 日的验证结果：用 Rust 调用 IMAPI2，对现有的 `2024/iso_root` 出盘耗时 3.6 秒，字节数与现有成品完全相同，盘内 28 个文件全部与源文件一致。

## 11. 安全、隐私与许可证

- **ODT 来源**：只从微软官方直链下载并校验签名。
- **安装端不联网**：安装端没有网络代码。唯一的对外通信是 `ospp.vbs` 按用户指定地址联系 KMS 服务器。
- **激活的边界**：只调用官方 `ospp.vbs`。不内置任何服务器地址，不包含仿真程序、服务或计划任务。
- **隐私**：激活时系统会把计算机 ID 发给用户指定的 KMS 服务器，这是 KMS 的标准行为，界面上注明。
- **许可证**：本项目以 GPL-3.0 开源。所有依赖库的许可证必须与 GPL-3.0 兼容（MIT、Apache-2.0、BSD、ISC 等）。光盘里附带 `LICENSE.txt`，"关于"页给出源码地址。
- **微软组件**：光盘里的 ODT 和 Office 安装文件是微软的未修改原版，版权归微软。它们的再分发条件由使用者自行确认。
- **代码签名**：v1.0 不做代码签名，从网上下载的 ISO 里的程序首次运行会出现 Windows 的未知发布者提示。列为后续演进。

## 12. 已核实的事实

以下事实在 2026 年 12 月 4 日对照微软官方文档或实际探测核实，是设计的前提。

| 事实 | 来源 |
|---|---|
| 所有批量授权产品打包在同一份核心文件里，下载配置里写哪些产品不改变体积；32 位和 64 位必须分两次下载 | [部署 Office LTSC 2024](https://learn.microsoft.com/en-us/office/ltsc/2024/deploy) |
| ODT 官方直链可用，实测版本 16.0.20527.20150，微软签名有效 | 实际下载探测；[ODT 发布历史](https://learn.microsoft.com/en-us/officeupdates/odt-release-history) |
| 版本历史接口返回各渠道的 build 列表，含发布日期 | 实际请求 `OfficeReleases` 接口 |
| LTSC 2024 的 6 个批量授权产品 ID | [部署 Office LTSC 2024](https://learn.microsoft.com/en-us/office/ltsc/2024/deploy) |
| LTSC 2024 专业增强版含 Access、Excel、OneNote、Outlook、PowerPoint、Word；不含 Publisher；Skype for Business 默认不装；Teams 不预装 | [Office LTSC 2024 概述](https://learn.microsoft.com/en-us/office/ltsc/2024/overview)、[部署 Office LTSC 2024](https://learn.microsoft.com/en-us/office/ltsc/2024/deploy) |
| LTSC 2021 专业增强版含 Access、Excel、OneNote、Outlook、PowerPoint、Publisher、Skype for Business、Teams、Word | [Office LTSC 2021 概述](https://learn.microsoft.com/en-us/office/ltsc/2021/overview) |
| 配置里第一个语言是 Office 界面语言，装完不能改；`en-gb`、`fr-ca`、`es-mx` 不支持 Project 和 Visio | [ODT 配置选项](https://learn.microsoft.com/en-us/microsoft-365-apps/deploy/office-deployment-tool-configuration-options)、[部署语言概述](https://learn.microsoft.com/en-us/microsoft-365-apps/deploy/overview-deploying-languages-microsoft-365-apps) |
| 同一台机器上所有 Office 产品必须同位数，与已装 Office 不一致会安装失败 | [ODT 配置选项](https://learn.microsoft.com/en-us/microsoft-365-apps/deploy/office-deployment-tool-configuration-options) |
| 往已有同一版本的目录下载时只下缺失的文件 | 同上 |
| Office 2016 和 Office 2019 于 2025 年 10 月 14 日停止支持；LTSC 2021 五年主流支持，没有扩展支持 | [GVLK 列表](https://learn.microsoft.com/en-us/office/volume-license-activation/gvlks)、[Office LTSC 2021 概述](https://learn.microsoft.com/en-us/office/ltsc/2021/overview) |
| 各产品 GVLK 是公开的；但 ODT 装出的批量版**不预装密钥**（实测），激活序列须含 `/inpkey` | [GVLK 列表](https://learn.microsoft.com/en-us/office/volume-license-activation/gvlks) + 2026-12-07 本机实测 |
| `ospp.vbs` 的位置、全部命令行选项、需要管理员权限、默认端口 1688；KMS 主机收到至少 5 个请求才开始激活 | [管理 Office 批量激活的工具](https://learn.microsoft.com/en-us/office/volume-license-activation/tools-to-manage-volume-activation-of-office)、[使用 KMS 激活](https://learn.microsoft.com/en-us/office/volume-license-activation/activate-office-by-using-kms) |
| Rust 默认编译产物依赖 `VCRUNTIME140.dll`，开启静态链接 CRT 后只依赖系统自带 DLL | 本机实验 |
| Rust 调用 IMAPI2 出 ISO、调用原生 Win32 控件、发起 HTTPS 请求均可行 | 本机实验，数据见开发计划 1.2 |
| 版本历史接口把 ODT 渠道名放在 `channelId` 字段，`channel` 是展示名（LTSC 渠道显示为 `LTSB*`）；匹配用 `channelId` | 2026-12-04 实际请求 |
| `OfficeClientEdition` 的合法值是 `64` 和 `32` | [ODT 配置选项](https://learn.microsoft.com/en-us/microsoft-365-apps/deploy/office-deployment-tool-configuration-options) |
| Office 2019 的六个批量授权产品 ID：`ProPlus2019Volume`、`Standard2019Volume`、`ProjectPro2019Volume`、`ProjectStd2019Volume`、`VisioPro2019Volume`、`VisioStd2019Volume` | [部署 Office 2019](https://learn.microsoft.com/en-us/office/2019/deploy) |
| 三个 LTSC 渠道的全部 18 个 GVLK 已逐字提取入库（catalog 模块）；语言表 95 项含英文名与标记，`en-gb`/`fr-ca`/`es-mx` 脚注与 Project/Visio 不支持一致 | 官方页面逐字提取（2026-12-04） |
| IMAPI2 的 FileSystemImage 在同一进程里并发初始化会失败（0xC0AAB138），`officeiso-iso` 用进程级互斥串行化 | 本机实测 |
| IMAPI2 纯 UDF 镜像在 0x8001 处是 UDF 桥描述符 `BEA01`，盘内含 `*UDF LV Info` 标识；与现有成品一致 | 本机实测 |

## 13. 决策记录

| 编号 | 决策 | 理由 | 日期 |
|---|---|---|---|
| D-01 | 不用 .NET，全部用 Rust 实现 | 用户要求体积小、速度快、不依赖运行时；本机实验验证可行 | 2026-12-04 |
| D-02 | 界面用系统原生 Win32 控件，通过微软的 `windows` 库调用 | 体积最小（实验程序 233 KB），不依赖图形渲染层，在虚拟机和远程桌面里最稳；对比方案 Slint 为 7.5 MB | 2026-12-04 |
| D-03 | 开启静态链接 CRT | 否则程序依赖 `VCRUNTIME140.dll`，干净的 Windows 上无法运行 | 2026-12-04 |
| D-04 | 安装端同时提供 32 位和 64 位构建，32 位构建作为通用入口并转交 64 位构建 | 用户要求同时提供两种；32 位程序在所有 x86 架构的 Windows 上都能启动 | 2026-12-04 |
| D-05 | 一个 ISO 放一个 LTSC 版本 | 每个 LTSC 版本的安装文件约 4 GB 起，合盘体积翻倍；清单已预留扩展点 | 2026-12-04 |
| D-06 | 2024、2021、2019 全部保留 | 用户决定 | 2026-12-04 |
| D-07 | 清单文件是安装端唯一数据来源 | 换内容不用改安装端代码；将来新增版本只改目录数据 | 2026-12-04 |
| D-08 | 一次安装只调用一次 `setup.exe /configure` | 现有方式对每个产品各调用一次，慢且容易出问题 | 2026-12-04 |
| D-09 | 激活只调用官方 `ospp.vbs`，不内置服务器地址 | 用户决定：只提供设置 KMS 和密钥的界面，不提供任何破解 | 2026-12-04 |
| D-10 | 项目以 GPL-3.0 开源 | 用户决定 | 2026-12-04 |
| D-11 | 下载和安装都锁定 build | 保证制作时下载的内容和安装时使用的内容完全一致 | 2026-12-04 |
| D-12 | 安装过程显示 Office 自带的界面 | 最稳妥；自绘进度列为后续演进 | 2026-12-04 |

## 14. 风险与待验证项

每项对应开发计划阶段 0 的一个任务，验证后把结论回填到本节。

| 编号 | 待验证的问题 | 如果不成立的影响 |
|---|---|---|
| ~~R-01~~ 已解决（2026-12-07 VM 实测） | 两种架构的文件放进同一个 `Office\Data` 目录后，只靠 `OfficeClientEdition` 各自安装成功 | 缓存和暂存方案按原设计执行 |
| ~~R-02~~ 已解决（2026-12-07） | 只读光盘 + 管理员 + 锁定 Version + 断网，三轮安装全部成功 | 无需额外处理，显式 SourcePath 即可 |
| ~~R-03~~ 已解决（2026-12-04） | `sysinfo` 模块统一处理注册表/Sysnative/ProgramW6432，32/64 位探针输出一致 | 激活和环境检测按模块实现 |
| ~~R-04~~ 已解决（2026-12-07） | 不写 `<ExcludeApp ID="Lync"/>` 时 Skype for Business 会安装；组件默认排除建模成立 | 2024 的组件清单照目录数据执行 |
| ~~R-05~~ 已解决（2026-12-04） | 进度用缓存字节轮询；退出码 0 成功 / 32 文件占用 / 2 缺版本描述 cab；无需管理员 | 制作端进度与取消语义按 SPIKE-RESULTS 执行 |
| R-06 | 双击盘符能否自动启动安装端 | 各系统的行为可能不同，需要明确告知用户 |
| ~~R-07~~ 文档部分解决（2026-12-04）：2019/2021 产品 ID 与 GVLK 已核实入库；组件清单装机确认待第二轮 VM 测试 | 目录数据已可用 |
| R-08 | 双击盘符依赖的 `autorun.inf` 在新系统上的支持程度 | 需要更多依赖根目录的可见程序 |
| R-09 | 未签名的程序从挂载的 ISO 启动时系统提示的具体表现 | 需要在文档里给出操作说明 |

## 15. 后续演进

以下不在 v1.0 范围内，按需安排：

- 校对工具（`ProofingTools`）选择。
- 制作端的命令行模式与配置档，取代旧版固定配置脚本（已从仓库移除）。
- 把已有的安装源导入缓存，避免重新下载。
- 静默安装加自绘进度。
- 一个 ISO 同时放多个 LTSC 版本。
- 代码签名。
- ISO 分卷输出，以及更精确的下载前体积估算。
