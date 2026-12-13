# ROS 2 的 ACE 双端与工程工具

PLAN-1010，auto-ros2 742ac11，auto-lang 基线 594f6dc647。入口与样例由兄弟仓 README.md、runtime.md、fixtures/auto_lab 维护。平台限 Humble、x86_64 Linux glibc、rmw_fastrtps_cpp。验证采用 Ubuntu 22.04 WSL 的独立 loopback。语言仓不引入 ROS 构建依赖。

## 旧版 v1 工程与运行

1. 准备项目 ROSIDL overlay 与 [接口束](interfaces-and-type-support.md)，同一工具链运行 `bash tools/build-runtime "$A/provider"`。该步骤离线按锁文件构建 ros-host、自动 F0 shim 与 provider，写入 runtime.json。使用全新目标目录隔离不同 overlay。
2. ament_cmake 工程包含 `$ENV{AUTO_ROS_SDK}/AutoRos2.cmake`，调用 auto_ros2_applications，colcon 构建并安装。interfaces.at 为保留名。main 的 0..255 原样映射为退出码，其他值统一返回 1。每个小写命名的独立 .at 程序共用 interfaces.at 和同一 provider。AV 在 ACE 调度器上求值，A2R 经 ace-a2x-rust 降低并用相同 rustc 编译，ELF 以 $ORIGIN 解析 provider。支持的运行时端点限 runtime.md 的显式适配集。
3. lib/包名 下的程序名带 _av 或 _a2r 后缀。share/包名/auto 保留程序、宿主、provider 和依赖锁。安装运行需要匹配的 ROS、项目接口、Python/ament、ldd 和系统库。无需 SDK 开发路径、Cargo 或 Rust 编译器。允许搬迁安装前缀。只消费可信的本机构建物，摘要用于检查版本漂移。
4. 应用构建前验证目标、ABI、工具链、接口声明与类型支持。运行前再核实际解析的 ELF 库、RMW、Fast DDS 类型支持、程序与运行时摘要。缺件、错误 ABI、过期接口、目标不符均先行失败。修改输入必须重建。移除或改名应用时需清洁安装。
5. 走查入口为独立域下 `python3 tools/check-installed`，支持 --case。含原生 Topic、Service、Action 对端、ROS 参数与 remap、ros2 run/launch、rosbag2 录放、Xvfb 中 RViz2 Image 订阅。独立接收方核对消息，未验收 GUI 像素。1018 与 1019 的完整示例套件另验。

## 载荷与观测

两端均以短期 EventView 描述符获得帧。保留 owner 后关闭原描述符，跨真实挂起重新按行或列读。已关闭、跨会话或移交后的旧访问被拒绝。拒绝复制模式返回 -95，发布后重写返回 -32。ros_clone_frame 显式深复制，ros_cdr_size 对 Image 显式编码一次，ros_stat 的 12/13 返回次数与字节。常规 typed 转发无 SDK 额外载荷复制或重编码。受控回退复制一次，追加 clone 后为两次。

64 KiB、1 MiB、4 MiB 带填充 Image 和大端 PointCloud2 验证字段与 data 全字节、批量访问及 owner 释放。ros_same_payload 对比同一会话两个有效非空缓冲区，仅返回同一性，地址不离开 Rust。tools/measure-installed 以同一可靠深度 3 负载分列 rclpy、双端保留和强制物化的往返与进程资源。计量分开列出 provider、宿主 Rust 分配和 SDK 复制。RMW loan 在本 profile 不可用，external_c_rmw_allocs=unknown，DDS 序列化另计。实测数见 [计划记录](../../plans/archive/1010-ros2-sdk-ace-dual-backend-and-tooling.md#9-复审记录)。无跨平台、硬实时或全链路零复制保证。

## 按应用包构建 v2（PLAN-1339）

`fixtures/auto_minimal` 展示 `AutoRos2.cmake` 的 `auto_ros2_applications(... BINDINGS ros2.bindings.json)`。使用 SDK tools 目录和独立的已安装接口包，在应用包执行 colcon 构建。构建阶段需要匹配的语言仓、SDK、Rust 和离线依赖。按清单和工程锁装配 `ros2-humble.v2`，按角色生成原生工厂与 Auto 类型，包内所有程序共用一份 provider。构建身份包含宿主、工具链、模板、生成规则、接口及实际发现的 Rust 包和前缀顺序。先构建临时目录，全部链接后才发布。CMake 的安装步骤在目标前缀中暂存并核对运行时和启动程序。更新中途重命名失败会撤销本次发布，恢复旧运行时和原有启动程序。删除应用时只清理旧清单记录的启动程序，保留同目录的其他工具。若回滚本身失败，报告保留目录。此保证针对本 SDK 管理的文件，不覆盖其他 ament 安装规则、掉电或并发安装。

该阶段开放普通消息的发布和订阅端点创建，示例用 String 检查发现与关闭。生成入口返回含节点与 key 的端点，正值表示创建成功。标量与字符串消息的收发见[运行语义](runtime-and-task-semantics.md) PLAN-1340。普通嵌套与集合见[接口规范](interfaces-and-type-support.md) PLAN-1341。服务的请求关联与应答权见[运行语义](runtime-and-task-semantics.md) PLAN-1342。动作的反馈、取消和终态见同页 PLAN-1343。视图与外层持有见同页 PLAN-1344。实际运行只读安装物与系统依赖，校验生成文件和共享库摘要、动态类型支持、应用与运行锁关联。保留 v1 auto_lab 入口和原有支持范围。完整重建与验证命令见 SDK README。

## 大载荷安装验证（PLAN-1344）

按 SDK README 先构建 payload_interfaces，加载前缀后为独立 auto_payloads 工程执行 `python3 -m auto_ros2.endpoints init`，经 colcon 安装。指定 PAYLOAD_INSTALL、PAYLOAD_CONTROLS 和四个独立回环域，使用 `bash tools/prepare-payload-ports` 预构建，`python3 tools/check-payload-ownership` 运行布局、六角色、转移与复制对照。另在旧 auto_lab 安装运行 `python3 tools/check-installed --case data-a2r`、`python3 tools/measure-installed --samples 10`。

新矩阵对照 64 KiB、1 MiB、4 MiB 带填充图像和大端点云，核对所有字段与载荷字节。共享、强制回退、再次克隆的累计深复制为 0、1、2 次。复制字节统计原生记录所有视图字段，显式 Image 编码独立计数。Rust 分配、会话驻留、进程 RSS 与延迟单列。新矩阵一次往返包含多种操作，旧矩阵分模式单测，不能直接据此推断吞吐提升。

## 接入独立接口包（PLAN-1345）

1. 从干净的 Humble 环境安装自有 ROSIDL 包，加载其 overlay，检查声明、生成的 Rust 接口和 Fast DDS 类型支持来自同一前缀。为新的 overlay 使用独立构建目录。SDK 和 ACE 只在构建期需要。
2. 应用的 package.xml 直接依赖所选接口包。将 `ros2.bindings.json` 放到同目录，`version` 为 1，`interfaces` 每项指定 `type`、可选的 `as` 和 `roles`。消息选择 `publisher`、`subscription`，服务与动作选择 `client`、`server`。例如 `{"type":"my_pkg/msg/Note","as":"Memo","roles":["publisher","subscription"]}`。
3. 在 SDK Python 模块可见的环境运行 `python3 -m auto_ros2.endpoints init "$APP"`，审核并提交锁。CMake 在 `ament_package()` 前包含 `$ENV{AUTO_ROS_SDK}/AutoRos2.cmake`，调用 `auto_ros2_applications("${CMAKE_CURRENT_SOURCE_DIR}/src" BINDINGS ros2.bindings.json)`。普通 Auto 文件使用生成的类型和操作。colcon 安装后，使用 `ros2 run 包名 程序名_av` 和 `ros2 run 包名 程序名_a2r`。移动应用时保留匹配的接口环境。
4. 角色或传递声明发生变化后，`python3 -m auto_ros2.endpoints check "$APP"` 报 `stale-project-lock`，保留原锁。检查差异后显式运行 `update` 并重建。不要在旧安装中替换 provider。两端在创建节点前核对运行清单，拒绝混装和遮蔽的类型支持。
5. SDK `tools/check-external-bindings` 在冻结后使用仓外包和独立对端核实安装、六角色、升级、拒绝和 v1 兼容。先按 README 记录 Git 身份并运行 `--freeze`，再创建带种子的输入。四个用例共需八个隔离回环域。实际接口、命令、输入摘要与两端逐项结果见[验收记录](../../plans/archive/1345-ros2-sdk-external-interfaces.md#9-复审记录)。工作缓存随计划清理，重新验收应使用新种子与独立对端。

以上实证限 x86_64 Ubuntu 22.04、Humble、Fast DDS。新包使用有界 UTF-8、嵌套默认值、固定数组、序列反馈与浮点结果。其他 IDL 的准入取决于模型与角色适配。官方例程、图形、硬件及发行另验。
