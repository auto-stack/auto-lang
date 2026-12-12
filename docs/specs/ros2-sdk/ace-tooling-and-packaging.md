# ROS 2 的 ACE 双端与工程工具

PLAN-1010，auto-ros2 c141a7b，auto-lang 基线 594f6dc647。入口与样例由兄弟仓 README.md、runtime.md、fixtures/auto_lab 维护。平台限 Humble、x86_64 Linux glibc、rmw_fastrtps_cpp。验证采用 Ubuntu 22.04 WSL 的独立 loopback。语言仓不引入 ROS 构建依赖。

## 工程与运行

1. 准备项目 ROSIDL overlay 与 [接口束](interfaces-and-type-support.md)，同一工具链运行 `bash tools/build-runtime "$A/provider"`。该步骤离线按锁文件构建 ros-host、自动 F0 shim 与 provider，写入 runtime.json。使用全新目标目录隔离不同 overlay。
2. ament_cmake 工程包含 `$ENV{AUTO_ROS_SDK}/AutoRos2.cmake`，调用 auto_ros2_applications，colcon 构建并安装。interfaces.at 为保留名。main 的 0..255 原样映射为退出码，其他值统一返回 1。每个小写命名的独立 .at 程序共用 interfaces.at 和同一 provider。AV 在 ACE 调度器上求值，A2R 经 ace-a2x-rust 降低并用相同 rustc 编译，ELF 以 $ORIGIN 解析 provider。支持的运行时端点限 runtime.md 的显式适配集。
3. lib/包名 下的程序名带 _av 或 _a2r 后缀。share/包名/auto 保留程序、宿主、provider 和依赖锁。安装运行需要匹配的 ROS、项目接口、Python/ament、ldd 和系统库。无需 SDK 开发路径、Cargo 或 Rust 编译器。允许搬迁安装前缀。只消费可信的本机构建物，摘要用于检查版本漂移。
4. 应用构建前验证目标、ABI、工具链、接口声明与类型支持。运行前再核实际解析的 ELF 库、RMW、Fast DDS 类型支持、程序与运行时摘要。缺件、错误 ABI、过期接口、目标不符均先行失败。修改输入必须重建。移除或改名应用时需清洁安装。
5. 走查入口为独立域下 `python3 tools/check-installed`，支持 --case。含原生 Topic、Service、Action 对端、ROS 参数与 remap、ros2 run/launch、rosbag2 录放、Xvfb 中 RViz2 Image 订阅。独立接收方核对消息，未验收 GUI 像素。1018 与 1019 的完整示例套件另验。

## 载荷与观测

两端均以短期 EventView 描述符获得帧。保留 owner 后关闭原描述符，跨真实挂起重新按行或列读。已关闭、跨会话或移交后的旧访问被拒绝。拒绝复制模式返回 -95，发布后重写返回 -32。ros_clone_frame 显式深复制，ros_cdr_size 对 Image 显式编码一次，ros_stat 的 12/13 返回次数与字节。常规 typed 转发无 SDK 额外载荷复制或重编码。受控回退复制一次，追加 clone 后为两次。

64 KiB、1 MiB、4 MiB 带填充 Image 和大端 PointCloud2 验证字段与 data 全字节、批量访问及 owner 释放。ros_same_payload 对比同一会话两个有效非空缓冲区，仅返回同一性，地址不离开 Rust。tools/measure-installed 以同一可靠深度 3 负载分列 rclpy、双端保留和强制物化的往返与进程资源。计量分开列出 provider、宿主 Rust 分配和 SDK 复制。RMW loan 在本 profile 不可用，external_c_rmw_allocs=unknown，DDS 序列化另计。实测数见 [计划记录](../../plans/archive/1010-ros2-sdk-ace-dual-backend-and-tooling.md#9-复审记录)。无跨平台、硬实时或全链路零复制保证。
