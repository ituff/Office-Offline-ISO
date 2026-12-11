# 技术验证记录(SPIKE-RESULTS)

> 阶段 0 的验证记录。每个结论注明日期和方法。开发计划的对应任务编号写在每节标题里;验证后的结论同步回填设计文档。
>
> 注：文中涉及 `OfficeIso-Test-W10LTSC21` 的内容是 2026-12-07 的历史记录；该 VM 已于 2026-12-09 按用户指示删除，其专用脚本也已清理。

## 已有结论(2026-12-04,宿主机,不需要虚拟机)

### 0.9(文档部分)2019/2021 的产品 ID、组件清单、GVLK

- **产品 ID 2019**:`ProPlus2019Volume`、`Standard2019Volume`、`ProjectPro2019Volume`、`ProjectStd2019Volume`、`VisioPro2019Volume`、`VisioStd2019Volume`,来自官方 [Deploy Office 2019](https://learn.microsoft.com/en-us/office/2019/deploy)。**R-07 文档部分解决**。
- **产品 ID 2021/2024**:与官方 "Product IDs supported by the ODT" 表逐字核对,与设计 7.2 一致。
- **GVLK**:三个版本全部 18 个密钥(6 套件 × 3 年)从官方 GVLK 页面逐字提取,已入库 `officeiso-core` 的 catalog 模块,单测校验密钥形状。
- **组件清单 2021 ProPlus**(官方 overview 页):Access、Excel、OneNote、Outlook、PowerPoint、Publisher、Skype for Business、Teams、Word。设计 7.3 的"两处说法不一致"现在按"Teams 不预装"处理,目录里 Teams 默认不装;0.9 的装机部分在虚拟机里最终确认。
- **组件清单 2019 ProPlus**:Word、Excel、PowerPoint、Outlook、OneNote(随 Office 2019 安装的 2016 版)、Access、Publisher、Skype for Business;2019 无 Teams(GVLK 页脚注:2019 没有 OneNote 2019 版,但随套件安装一个 OneNote)。装机部分待 0.9 虚拟机验证。
- **仍待虚拟机确认**:标准版(2024/2021/2019)的组件清单(任务 0.10);Skype for Business 2024 的 ExcludeApp 行为(任务 0.5)。

### 语言表与 Visio/Project 标记(部分对应 0.9)

- 官方 deploying-languages 页共 95 种语言,逐字提取 tag + 英文名入库;脚注 [1] 原文:"This language is only available for Version 2108 or later, but isn't available in Project or Visio",对应 `en-gb`、`fr-ca`、`es-mx` 三种,与设计 7.4 一致。中文/日文/本地化名称为项目自维护的显示字符串。
- 2026-12-04 实测 ODT 直链 `setup.exe` 仍为微软签名有效、版本 16.0.20527.20150(与上一会话结论一致)。

### 版本历史接口(对应设计 8.4,非阶段 0 任务但影响 R-05 之后的行为)

- **接口字段有变化**:ODT 渠道名现在在 `channelId` 字段(`PerpetualVL2024` 等);展示字段 `channel` 对 LTSC 渠道显示 `LTSB2024`/`LTSB2021`/`LTSB`。2024 渠道 15 个 build,2021/2019 各 1 个。客户端已按 `channelId` 匹配,真实响应已存为测试夹具(`tests/fixtures/office-releases.json`)。

### IMAPI2 并发限制(对应任务 1.7,新发现)

- 同一进程里并发创建多个 `IFileSystemImage` 会在初始化阶段失败(0xC0AAB138"无法初始化 data 存储文件")。`officeiso-iso` 已用进程级互斥把整个 COM 段(含结果流读取)串行化。并发测试(3 个测试并行出盘)通过。
- 纯 UDF 镜像(`FsiFileSystems(4)`)在偏移 0x8001 处是 UDF 桥描述符 `BEA01`(不是 ISO9660 的 `CD001`),盘内含 `*UDF LV Info` 标识;与现有成品行为一致,Windows 正常挂载。
- 4.1 GB 回归:`2024/iso_root` 出盘 4,369,481,728 字节,与现有成品逐字节同大小,耗时 8.9 秒(release 构建)。测试位于 `officeiso-iso/tests/big_dir.rs`(`#[ignore]`,手动跑)。

### 构建工具链(对应任务 1.8 及开发计划 1.1)

- `rustup target add i686-pc-windows-msvc`:官方源下载极慢(40 分钟不足 2 MB);`RUSTUP_DIST_SERVER=https://mirrors.ustc.edu.cn/rust-static` 数秒完成。已装入。
- 32 位安装端 `OfficeInstaller.exe`(i686,静态 CRT,release):280 KB;64 位 `OfficeInstaller64.exe`:317 KB。**均满足设计 1.3 的 <1 MB**。制作端(内嵌两个安装端 + 图标 + 二维码 + GPL 全文):945 KB。
- embed-resource 3.0:`compile(path, embed_resource::NONE).manifest_required()`;`.rc` 文件里的路径必须用正斜杠(rc.exe 把反斜杠当转义序列);路径相对 build.rs 的 CWD(crate 目录),资产在 `src/assets/` 是 `../../assets/`,仓库根 LICENSE 是 `../../../LICENSE`。
- `OfficeClientEdition` 合法值核实为 `64`/`32`(不是 `86`)。

## 待验证(需要虚拟机,阶段 0 其余任务)

- 0.0 虚拟机操作通道(进行中)
- 0.1 两种架构同目录安装(R-01)
- 0.2 多产品单次安装
- 0.3 只读光盘/管理员/锁版本安装(R-02)
- 0.4 32 位重定向(R-03)
- 0.5 Skype for Business 2024 配置写法(R-04)
- 0.6 ODT 静默下载行为(R-05)
- 0.7 双击盘符(R-06、R-08)
- 0.8 激活流程
- 0.9/0.10 装机确认部分
- 0.11 已装 Office 检测方式
- 0.12 未签名程序提示(R-09)

## 2026-12-04 追加(宿主机可直接验证的部分)

### 0.4 32 位重定向(R-03)——已解决

- `officeiso-winui` 新增 `sysinfo` 模块:64 位注册表视图用 `RegGetValueW` + `RRF_SUBKEY_WOW6464KEY`;程序目录用 `ProgramW6432`;`Sysnative` 探测仅对 32 位进程返回有效路径。
- 同一份探针代码(`officeiso-installer/examples/sysinfo-probe.rs`)分别以 i686 和 x64 构建、在同一台 64 位宿主机上运行:
  - 注册表(`ClickToRun\Configuration` 的 ProductReleaseIds/Platform/VersionToReport)、`Program Files`、`Program Files (x86)`、按 Office 位数推导的 `ospp.vbs` 目录:**两种位数完全一致**;
  - `is_wow64_process`(32 位 true / 64 位 false)和 `Sysnative`(仅 32 位可见)是预期差异。
- 结论:R-03 的处理方式成立,集中在 `sysinfo` 模块即可。

### 0.6 ODT 静默下载行为(R-05)——行为表

在宿主机(非管理员会话,装有 Microsoft 365 的机器)实测 `setup.exe /download`,配置由 `officeiso-core` 的下载配置生成器产出(LTSC 2024 × x64 × zh-cn/en-us × 6 产品):

| 观察项 | 结论 |
|---|---|
| 是否需要管理员 | 不需要。非管理员会话全程可用 |
| 进度来源 | ODT 静默执行无控制台输出;进度只能靠缓存目录字节统计(0.5 s 轮询可行),`%TEMP%` 下有 C2R 日志(`MINISTATION-*.log`)可解析 |
| 文件出现顺序 | `v64_<build>.cab` → `i640.cab` 等引导 cab → `stream.x64.x-none.dat`(约 2.9 GB,先预分配再填充)→ `stream.x64.x-none.arm64x.dat`(455 MB,该 build 新增)→ 语言包 |
| 总体积 | x64 + zh-cn + en-us + 6 产品 = 4.1 GB(与旧版 2024 数据一致) |
| 退出码 | `0` 成功;`32` = 文件共享冲突(`stream.x64.x-none.dat` 被占用,Win32 0x20);日志里 `ErrorMessage: "Failed to open file"` |
| 取消(重点) | `kill` 掉 setup.exe **不会停止底层下载**:机器上存在 C2R 服务(OfficeClickToRun)时,该服务把操作继续跑完。取消后立即重试会因文件被服务占用而以退出码 32 失败;等服务把那轮下载做完后重试即可 |
| 续传 | 重跑同一条 `/download` 命令只补缺失文件;实测全量缓存就位后重跑 27.7 s 退出码 0、缓存 +0 B |
| 新发现 | 该 build 的 x64 下载含 `stream.x64.x-none.arm64x.dat`(455 MB)。ISO 体积估算和双架构目录验证(0.1)时要注意 |

对制作端的影响(回填设计):
1. **取消语义**:结束 ODT 进程树只是"取消等待";底层传输可能由 C2R 服务继续。制作端取消后若立即重试,要先等缓存文件解锁(重试时捕获退出码 32 并提示"上一次下载仍在写入,稍后自动重试")。
2. 进度显示用缓存目录字节轮询,与设计 8.5 一致。
3. 下载无需提权,制作端可以保持 asInvoker。

脚本:`scripts/` 下保留 `create-vm1.ps1`(建第一台 VM)与 `list-images.ps1`;ODT 行为的探针是 `officeiso-builder/examples/odt-spike.rs`。

### 任务 0.0 进行中的发现

- 软件库镜像状态有变(2026-12-04 复查):Windows 11 25H2 zh-CN 变成云端占位(ReparsePoint),而 **Windows 11 企业版 LTSC 2024 zh-CN(4.92 GB)和 Windows 10 企业版 LTSC 2021 zh-CN(4.70 GB)都已在本地**。因此第一台 VM 改用 Windows 11 企业版 LTSC 2024(同样是 Office LTSC 2024 的官方支持平台、同为简中系统),第二台仍按计划用 Windows 10 LTSC 2021。25H2 恢复本地后可随时加做第三台。
- PowerShell 5.1 通过 IMAPI2 COM 写 ISO 会原生崩溃进程(exit 127):`IFileSystemImage` 可用、`CreateResultImage` 可用,但在 C# interop 读 IStream 时崩溃。**应答盘改用 `officeiso-iso` 的 Rust 封装出盘**(`examples/make-iso.rs`)。

### 任务 0.0 的阻塞点(需要用户处理)

- `OfficeIso-Test-W11` VM 已创建(Gen2、6 GB、4 vCPU、100 GB 动态 VHDX、vTPM、Default Switch、两张光盘:系统镜像 + 应答盘),配置在 `D:\VMachines\OfficeIso-Test\`。
- **vmms 对这台 VM 的操作队列被 OneDrive 路径的系统镜像卡死**(启动请求一直停在 "Starting",后续的关机/换盘操作也都超时)。根因是镜像文件是 OneDrive 云端占位,SYSTEM 账户读取被文件过滤器阻塞。解法(按顺序):把镜像设为"始终保留在此设备"或复制到本地 → 重启电脑(或重启 "Hyper-V 虚拟机管理服务",注意会短暂影响所有 VM 的管理操作,不影响正在运行的系统)→ `Set-VMDvdDrive` 改挂本地镜像 → `Start-VM`。脚本 `scripts/create-vm1.ps1` 可重复使用(VM 已存在时先 `Remove-VM -Force` 再跑)。
- 重复一遍镜像现状:软件库(OneDrive)里**全部** Windows 镜像都是云端占位;`[4724256]` 这个属性值 = `RecallOnDataAccess|Pinned|Offline`,不要误判为本地文件。本地判定标准:attributes 里没有 `RecallOnDataAccess`/`Offline`/`ReparsePoint`,且读取能立即返回。

### 任务 2.1(提前完成部分)winui 框架

- `officeiso-winui` 已实现设计 10.1 的全部模块:窗口类/消息循环、11 种原生控件(标签、按钮、复选框、单选、分组框、单行/多行输入、下拉框、带复选框列表、进度条、SysLink 超链接)、单列布局(自动行 + 组内绝对定位)、系统 UI 字体(NONCLIENTMETRICS)、DPI 缩放与 WM_DPICHANGED 重排、三语字符串表(`Strings`/`StrKey`,窗口注册制)、后台任务(PostMessage 投递 TaskEvent,跨线程只传消息)。
- 演示程序 `officeiso-installer/examples/ui-demo.rs` 在宿主机(RDP 会话、100% DPI)实测截图:中文与日文两种启动语言的全部控件渲染正确、系统主题生效、复选框状态正确;语言切换按钮走 `set_language`(与单测同路径)。
- 待办:200% 缩放验收与运行时三语切换的截图确认,需要虚拟机(任务 2.1 的 VM 验收部分)。
- 实现注意(已踩坑):SysLink 类需要 comctl32 v6 清单,example 二进制不嵌资源故用 Label 代替;GroupBox 必须带 WS_CHILD;windows 0.62 的 `SetWindowPos` hwnd 是裸参数、insert-after 是 Option;`HWND` 跨线程用裸值(isize)传递。

### 任务 0.0 续(2026-12-06):通道打通

- 镜像同步到本地后复查:VM 其实早已在运行(此前的 "Starting" 是 vmms 过渡读数),但**客户机心跳 NoContact**——Gen2 从 DVD 启动会先停在 "Press any key to boot from CD/DVD",应答文件挡不住这个提示;超时后落到空 VHDX,一无所获。
- **解法:重启 VM 后用 Hyper-V WMI 键盘(`root\virtualization\v2` 的 `Msvm_Keyboard::TypeKey(13)`)每 300 ms 发一次回车**,几秒内穿过提示进入安装;安装随即开始(CPU 18%,心跳 OkApplicationsUnknown)。脚本:`scripts/vm-boot-spam.ps1`(顺带启用了来宾服务接口,供后续 `Copy-VMFile`)。
- 两个 LTSC 镜像已复制到 `D:\VMachines\OfficeIso-Test\iso\`(w11-ltsc-2024-zh-cn.iso / w10-ltsc-2021-zh-cn.iso),VM 光盘今后一律挂这个本地目录。

### 任务 0.0 完成(2026-12-07)

- **根因复盘**:此前 PowerShell Direct 一直"凭据无效",不是账号问题——脚本写凭据文件时冒号后多了个空格,解析出的密码带前导空格(应答文件里的真密码没空格,所以交互登录、autologon 都正常)。教训:比较凭据问题先打印解析值。
- 全通道验收结果(脚本 `scripts/vm-channel.ps1`):
  - 文件拷入:PowerShell Direct 传 base64(242 KB 进桌面);`Copy-VMFile` 依赖的来宾服务接口未运行,改用直连通道;
  - GUI:计划任务 `OfficeIsoDemo` 在 tester 桌面会话启动 `ui-demo.exe`,WMI 缩略图截图确认渲染正确(布局/三语/控件与宿主机一致)——**任务 2.1 的 VM 验收项同步通过**;
  - 光盘:挂载 W10 LTSC 2021 ISO,来宾识别为 CD-ROM;
  - 断网:`Disconnect-VMNetworkAdapter` 后来宾 Up 适配器 0,重连 Default Switch 后恢复 1;
  - 检查点:`clean` 基线已建(清理 demo/计划任务/多余光盘之后),并完成一次还原演练。
- VM 现状:Windows 11 企业版 LTSC 2024 zh-CN(26100),tester 自动登录,`clean` 基线可用,随时可以开跑 0.1–0.3、0.5、0.7–0.12。
- 新工具:WMI 键盘自动按键(`vm-boot-spam.ps1` 穿引导提示、`vm-unlock.ps1` 解锁会话)、WMI 控制台缩略图截图(`vm-thumbnail.ps1`,不需要管理员、不受宿主机前台窗口影响——比 PrintWindow/CopyFromScreen 可靠)。

### 0.1 / 0.2 / 0.3 / 0.5 / 0.11(2026-12-07,VM 实测,R-01、R-02、R-04 收口)

在 OfficeIso-Test-W11(Windows 11 企业版 LTSC 2024 zh-CN)上完成三轮离线安装,全部断网、从只读光盘、锁定 Version:

| 轮次 | 配置 | 结果 |
|---|---|---|
| 0.1a | x64、ProPlus、zh-cn+en-us、排除 Lync | ✅ 退出码 0;Platform=x64;WINWORD 就位 |
| 0.1b | x86、同上 | ✅ 退出码 0;Platform=x86;注意 32 位 Office 在 Program Files (x86)——检测必须走 R-03 的 sysinfo 模块 |
| 0.2+0.5 | x64、ProPlus+VisioPro+ProjectPro 一次调用、Access/Outlook 排除、Lync 不排除 | ✅ 退出码 0;三产品同装;Access/Outlook 未装;**lync.exe 存在** |

结论:
- **R-01 解决**:两种架构文件放同一个 `Office\Data\<build>\` 目录,`OfficeClientEdition` 64/32 各自正确安装,互不干扰。
- **R-02 解决**:只读光盘 + 管理员 + 显式 `SourcePath` + 锁定 Version → 全程离线安装成功(网卡断开状态)。
- **R-04 解决**:**2024 ProPlus 里不写 `<ExcludeApp ID="Lync"/>` 时,Skype for Business 会被安装**。目录数据的建模成立:SfB 作为 `default_installed=false` 的组件,未勾选 → 写 ExcludeApp;勾选 → 省略 ExcludeApp。
- D-08 验证:一次 `/configure` 装三个产品,无需逐产品调用。
- **0.11**:已安装 C2R 的检测值即 `HKLM\SOFTWARE\Microsoft\Office\ClickToRun\Configuration` 的 `ProductReleaseIds`(逗号分隔多产品)、`Platform`(x64/x86)、`VersionToReport`、`ClientFolder`——写入设计文档 9.2 的实现依据。
- 主语言 zh-cn 生效(ClientCulture=zh-cn),en-us 附加语言资源目录(1033)就位。
- 退出码表新增:setup `/configure` 成功 = 0。
- 排查手段沉淀:客户机 setup 日志在 `%TEMP%\OFFICEISO-*.log`;"Cannot download and extract version descriptor"+退出码 2 = 光盘缺 v64/v32 版本描述 cab(必须在 `Office\Data\` 根,内容 cab 在 `<build>\` 子目录——DESIGN 5 布局的实测确认)。

### 0.8 激活流程(2026-12-07,VM 实测,用户指定的联调 KMS 主机)

- 前置发现:ODT 装出的批量版**无预装密钥**(`/dstatusall` 报 0xC004F014 / "No installed product keys detected"),与 GVLK 页"默认预装"的说法不符;激活序列必须含 `/inpkey`(DESIGN 9.8/12 已修正)。
- **完整序列实测通过**:三把目录 GVLK `/inpkey` → `Product key installation successful` ×3 → `/sethst:<主机>` → `Successfully applied setting` → `/act` → **`Product activation successful` ×3** → `/dstatusall` 出现 3 条 `---LICENSED---`。测试机恢复用 `/remhst`(exit 0)。
- ospp.vbs 实际路径:`C:\Program Files\Microsoft Office\Office16\ospp.vbs`(无 root 前缀);安装端按 4 个候选探测(root 与非 root × 两种 Program 文件目录)。
- 解析要点(安装端 9.8 实现):`/dstatusall` 输出按 SKU 分块(`SKU ID` → `LICENSE STATUS` → `ERROR CODE`);激活判定 = 过滤出 `---LICENSED---` 块;无密钥 SKU 条目的 `UNLICENSED / 0xC004F014` 是常态,不算失败。
- 测试脚本:`scripts/vm-test-08.ps1`(完整序列+remhst)、`vm-test-08b.ps1`(inpkey+sethst+act+dstatus);主机地址只在参数里,不入库。

### 阶段 2 冒烟(2026-12-07,进行中记录)

- **安装端向导在 VM 中的实测**:从只读光盘(挂载 ISO)以提升的计划任务启动 `OfficeInstaller64.exe`:
  - 无界面自检 `--selftest` 通过:清单解析(2024/x64/2 语言/6 产品)、环境检测(X64、非 WOW64、无已装 Office、无 MSI、无运行进程、ospp 未装时为空)、安装配置生成到临时目录,退出码 0;
  - 向导窗口正常显示,三语按 **Win32 `GetUserDefaultUILanguage`** 正确选择中文(此前用环境变量启发式会误判为英文——已修正 `sysinfo::system_ui_language`);
  - 窗口截图经 WMI 缩略图确认(欢迎页、上一步/关于/下一步布局正确)。
- 踩坑记录:
  - 安装端清单 `requireAdministrator`,在 PS Direct(非提升)会话里直接启动会卡在不可见的 UAC 提示;冒烟统一走 `schtasks /RL HIGHEST` + `.cmd` 包装(`cmd /c` 嵌套引号在 schtasks 里不可靠);
  - 两个向导进程并存会干扰 UIA,冒烟脚本先 `taskkill` 再启动;
  - 消息循环补了 `IsDialogMessageW`(Tab 焦点、Enter 默认按钮),提升键盘/读屏可用性。

### 阶段 2 冒烟的补充记录(2026-12-07)

- **UIA 自动化尝试未成功**:驱动脚本通过提升的计划任务在客户机里运行,UIA 能找到向导窗口,但按钮查找/调用阶段无进展(未报错即挂起),原因未完全定位。附带发现:**PowerShell 5.1 读取 UTF-8 无 BOM 脚本会按 ANSI(GBK)解析**,含中文的脚本必须带 BOM 写入(`EF BB BF`),否则字符串(如按钮名"下一步")不匹配、甚至解析失败——部署脚本一律加 BOM。
- 因此改为**测试专用 `--autoinstall` 模式**:安装端用清单默认选择走真实管线(生成配置→`setup.exe /configure`→退出码),用于无 UIA 的端到端验证;向导 UI 已通过截图单独验证,两者结合覆盖 TC-04 的实质内容。
- 计划任务落在"仅用户登录时运行"上下文,自动登录的 tester 会话即可执行;命令行同样用 `.cmd` 包装并重定向输出。

### 端到端安装通过(2026-12-07,VM 实测)

- 从只读光盘(挂载 smoke-installer.iso)运行 `OfficeInstaller64.exe --autoinstall`(测试模式,清单默认选择):
  - 读取光盘根 `manifest.xml`(2024 / x64 / zh-cn+en-us / 6 产品)→ 生成安装配置到临时目录 → `setup.exe /configure`(显式 SourcePath=F:\)→ **退出码 0**;
  - 注册表验证:`ProductReleaseIds=ProPlus2024Volume`、`Platform=x64`、`WINWORD.EXE` 存在;
  - 全程断网、只读光盘、锁定 build,与阶段 0 的 0.1a/0.3 结论一致,且这次是由安装端程序自身完成(TC-04 的实质内容)。
- PS Direct 在安装高峰期偶发 `PSSessionStateBroken`(瞬时),冒烟脚本需容错重试;已记录。

### 制作端管线实跑(2026-12-07,宿主机)

- `run-pipeline` 示例(与向导进度页同一代码):ODT 获取+签名校验 → build 解析 → x64 下载(命中缓存,+0 GB)→ 暂存(硬链接)→ 清单 → UDF ISO → SHA-256。
- 产物:`Office_LTSC_2024_x64_2langs_16.0.17932.21140.iso`,4,105,175,040 字节,出盘 3.3 秒;`.sha256` 内容与 PowerShell `Get-FileHash -Algorithm SHA256` 独立计算一致(665CE93E…2EE9B)。
- 管线生成的清单在单测里被真实解析回数据(仅所选产品、构建号、ODT 版本)。
- 说明:再在 VM 里对该 ISO 做 `--selftest` 的尝试因测试脚本上下文问题未取得输出(安装端在本 ISO 等价布局上已通过 `--autoinstall` 实测),该验证留作 3.9 全流程时补做。

### 制作端闭环验证与一个关键坑(2026-12-07)

- **坑**:直接 `cargo run`/`cargo build` 构建制作端(bin 或示例)时没有设置 `OFFICEISO_INSTALLER_DIR`,build.rs 会嵌入 **8 字节占位文件**;用它出盘得到的 ISO 里安装端无效,客户机运行时报"与 Windows 版本不兼容"(退出码 216)。冒烟时真实踩到。
  - 修复:管线在出盘前检查两个内嵌安装端的 PE 头("MZ" 且长度 ≥1 KB),不满足直接失败并提示用 `build.ps1` 构建;
  - 正确构建方式:`build.ps1`(内部先构建安装端、再带环境变量构建制作端);开发时跑示例需 `export OFFICEISO_INSTALLER_DIR=...\dist\installer`。
- ODT 发布者名校验(3.2 完成):`CryptQueryObject` 拿签名存储 → 枚举证书,**第一个证书即签名者**,`CertGetNameStringW` 读出 "Microsoft Corporation";管线要求名称含 "microsoft";链信任仍由 `WinVerifyTrust` 兜底。实测输出:`ODT 签名校验通过(签名者: Microsoft Corporation)`。

### 制作端 → 安装端闭环通过(2026-12-07)

- **用制作端管线产出的 ISO**(`Office_LTSC_2024_x64_2langs_16.0.17932.21140.iso`,4.11 GB,SHA-256 `BC95966B…96C5`,ODT 签名者 Microsoft Corporation 校验通过)挂载到 VM 的只读光盘,运行 `OfficeInstaller64.exe --autoinstall`:
  - **setup 退出码 0**;Windows 出现"一切已就绪!"完成提示(截图存 `vm-installed.png`);
  - 注册表:`ProductReleaseIds=ProPlus2024Volume`、`Platform=x64`、`VersionToReport=16.0.17932.21140`(与清单锁定一致)、Word/Access 已装、Skype for Business 未装(默认排除,与清单 default 一致)、`ospp.vbs` 就位。
- 至此 **TC-11 的核心链路**(制作端出 ISO → 安装端离线安装)与 **TC-04**(ProPlus/中文/x64)实质内容均通过。

### TC-12 重复制作(2026-12-07,实测)

同参数连续制作两次:第二次 `/download` 命中缓存 **+0 GB**、ODT 复用已校验的文件,整条管线(解析→暂存→出盘→校验值)在数秒内完成(ISO 写入 3.3–3.5 秒),证明缓存复用与增量下载符合设计 8.6。

### 第二台测试 VM(2026-12-07,创建中)

`OfficeIso-Test-W10LTSC21`(Windows 10 企业版 LTSC 2021 zh-CN,Gen2、2 vCPU、4 GB、80 GB 动态 VHDX、Default Switch)已创建并开始无人值守安装;凭据存 `guest-credentials-w10.txt`(不入库)。用途:任务 0.7(双击盘符)与 0.9/0.10(LTSC 2021/2019 装机确认)。脚本:`scripts/create-vm2.ps1`。

### LTSC 2021 渠道与 ISO(2026-12-07,制作端实测)

- 第二台 VM 就绪并验证:`OfficeIso-Test-W10LTSC21` = Windows 10 企业版 LTSC 10.0.19044 zh-CN,tester 账号与 PS Direct 通道正常,`clean` 基线已建。
- 制作端管线以 2021 参数运行:版本接口解析 `PerpetualVL2021` 最新 build = **16.0.14334.21048**;下载 x64 载荷(约 3.3 GB,缓存路径 `cache\PerpetualVL2021\<build>\x64`),出盘 `Office_LTSC_2021_x64_2langs_16.0.14334.21048.iso`(**2.65 GB**,UDF,SHA-256 `0E4ECE93…70C2`)。
- 说明:2021 载荷明显小于 2024(2.65 GB vs 4.11 GB),与旧版 2024 数据的体积差异一致。

### 0.7 盘符启动行为(2026-12-07,VM2 程序化观测)与一个清单 bug

- 在 Win10 LTSC 2021 客户机挂载含 `autorun.inf` 的光盘后:
  - `ShellExecute("F:\\")` 直接失败("服务器运行失败"),**不是**双击盘符的有效等价物;
  - `explorer.exe F:\` 打开文件夹,未启动 `OfficeInstaller64.exe`(进程数 0/0);
  - `DisableAutoplay=0`(未禁用自动播放)。
  - 结论:程序化无法可靠复现“双击盘符/插入光盘”的 AutoPlay 行为,TC-01 需要人工观察;根目录可见入口程序仍是保底路径(设计 R5 成立)。此项待人工确认后勾销。
- **清单 bug(已修)**:`run-pipeline` 示例固定用 2024 产品 ID,生成 2021 清单时产品过滤为空,安装端报 `missing <Products> inside <Office>`(解析器正确拦截)。修复:示例按年份取产品;管线新增校验——所选产品必须属于该 LTSC 年份,否则直接失败并给出明确提示(防止再次生成空 `<Products>` 的清单)。
- 2021 ISO 重新生成:2.65 GB,SHA-256 `E4AF0DC9…CD8F`。

### 0.9/0.10 LTSC 2021 装机确认(2026-12-07,VM2 实测,通过)

- 用制作端管线产出的 2021 ISO(2.65 GB,build 16.0.14334.21048)在 Win10 LTSC 2021 虚拟机只读光盘运行 `OfficeInstaller64.exe --autoinstall`:
  - **setup 退出码 0**;`ProductReleaseIds=ProPlus2021Volume`、`Platform=x64`、`VersionToReport=16.0.14334.21048`;
  - 组件实测:Word / Excel / PowerPoint / Outlook / OneNote / **Access / Publisher / Skype for Business 均安装**;**Teams 未安装**——与 `officeiso-core` 目录数据中 2021 ProPlus 的默认组件定义完全一致(Teams 作为可选组件默认排除)。
- 结论:**0.9 的 2021 部分收口**(产品 ID、GVLK、组件清单经装机验证);2019 的装机部分待同法验证。TC-21 的 2021 分支同时通过。

### LTSC 2019 渠道与 ISO(2026-12-07,制作端实测)

- 管线以 2019 参数运行:`PerpetualVL2019` 最新 build = **16.0.10417.20236**;x64 载荷约 2.7 GB;出盘 `Office_LTSC_2019_x64_2langs_16.0.10417.20236.iso`(**2.13 GB**,SHA-256 `873855D7…AE51`)。
- 装机确认在 VM2(同一台 Win10 LTSC 2021,还原 `clean` 后)进行中。

### 0.9 LTSC 2019 装机确认(2026-12-07,VM2 实测,通过)

- 2019 ISO(2.13 GB,build 16.0.10417.20236)在 Win10 LTSC 2021 虚拟机只读光盘 `--autoinstall`:**setup 退出码 0**;
- `ProductReleaseIds=ProPlus2019Volume`、`Platform=x64`、`VersionToReport=16.0.10417.20236`;
- 组件实测:Word / Excel / PowerPoint / Outlook / OneNote / Access / Publisher / **Skype for Business** 全部安装,**Teams 未安装**——与目录数据一致(2019 无 Teams)。
- **R-07 完全收口**:2019/2021 的产品 ID、GVLK、组件清单均经官方页面核实并在虚拟机装机验证;2024 此前已验证。
- **TC-21 通过**(2021、2019 分支):两个版本的 ISO 均由制作端管线生成并在虚拟机安装成功。

### 任务 3.4 取消(2026-12-07,实现完成)

- 制作端进度页新增“取消”按钮:共享 `Cancel` 标志(原子布尔)。
  - 下载阶段:检测到取消即结束 ODT 进程,已下载文件保留在缓存(可续传,符合设计 8.9);
  - 写 ISO 阶段:进度回调检测到取消即中止,**删除未写完的 ISO 与暂存目录**,不留半成品;
  - 取消后界面进入“完成”页并显示“失败: cancelled”的本地化提示(后续可再润色文案)。
- 管线 `run` 现接收 `Cancel`;`run-pipeline` 示例传入永不取消的标志。
