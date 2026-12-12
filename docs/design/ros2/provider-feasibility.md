# ROS2 SDK：原生provider与传感器数据边界合同

**历史研究记录。** 本文保留 1007 A 批截至 2026-12-07 的候选、原生观测与当时限制。后续决策见[1007 归档](../../plans/archive/1007-ros2-sdk-platform-and-provider-contract.md)和[平台规范](../../specs/ros2-sdk/platform-and-provider.md)。正式包版本和摘要以[官方输入](../../specs/ros2-sdk/official-example-input.md)为准。普通 Auto 的已验范围见[SDK 规范](../../specs/ros2-sdk/project.md)。

## 1. A 批研究范围

用户选定方向为传感器采集与数据处理，设备未定，先覆盖通用数据路径。以已有WSL Ubuntu22.04/Humble/x86_64/FastDDS作为提前功能实验环境；尚不冻结正式ROS发行版、目标架构、设备或产品预算。

rclrs 0.8.0保留为首选候选，原生接口采用ros-env 0.3.0/rosidl_runtime_rs 0.7.0。它们属于Rust客户端及原生类型支持，不能因此宣称ACE自动binding、Linux ABI、Auto资源或AV/A2R运行可用。正式选型须在1007-B核对M1正式tag及967/968/969/978所需正式接口之后完成。

不改变ACE核心、标准库、根Cargo依赖或固定测试组；不创建产品SDK仓；不消费未合入M1/M2分支；不承接945–948的任何前探。当前分支成果不得作为1008–1012的已交依赖。

本机环境身份（2026-12-07复核）：WSL Ubuntu22.04.5 x86_64、ROS Humble、`rmw_fastrtps_cpp` 6.2.10、rclrs 0.8.0（Cargo.lock SHA256 `ca0051411065cb1cc1a615851a65bde4b068c1c38f8d72fa7999ca97de054be5`）。全部运行结论只对该环境成立，不外推到其他RMW/发行版/架构。

## 2. 分层与类型身份

候选数据流：ROSIDL接口包→原生类型支持→rclrs provider→受检宿主边界→Auto类型/有界缓冲区→用户处理函数。A只验证前三层及设计边界；实际Auto类型生成属于1008，资源/异步接入属于1009/ACE原owner。

类型身份至少包含ROS发行版、接口包版本/IDL内容hash、依赖闭包、原生类型支持生成器、Rust runtime/client版本、目标triple及generator版本。不能只记录消息短名；不同包中的Fibonacci反馈字段可能分别命名为sequence或partial_sequence，生成器必须读取实际接口。

Humble没有 `rosidl_runtime_py.type_hash`，share目录也没有 `*typehash*` 边车文件，因此当前接口身份=发行版＋dpkg包版本＋IDL文件SHA256。若正式目标发行版带类型hash，生成准入须改为消费该hash。

现有Humble环境提供发行包管理的Rust消息产物和rosidl_generator_rs。正式安装recipe必须声明这些依赖并核对可用性；不能假定所有仅安装ROS基础库的环境都具有相同产物。ros-env依AMENT路径发现生成的Rust接口，SDK构建缓存必须包含相应来源身份。

## 3. 传感器数据合同候选

| 数据形态 | 字段/结构保真 | 业务辅助层额外责任 | 默认数据路径 |
|---|---|---|---|
| Image | Header、height/width、encoding、endianness、step、uint8序列 | 检验消息预算与step×height、encoding/stride语义及溢出；不能无依据假定每像素一字节或无padding | 连续byte缓冲区；表示选择见§10 |
| PointCloud2 | Header、height/width、PointField、point_step/row_step、endianness、uint8序列、is_dense | 检查每field的datatype/count/offset范围、布局与row padding；允许有组织点云与有效padding，不错误强制紧密布局 | 原始bytes＋布局描述，避免逐点动态对象展开 |
| Imu | Header、四元数/向量、固定协方差数组 | 保留未知协方差等原消息约定，单位/坐标依项目合同，不能擅自填零当有效值 | 类型化固定数值结构 |
| LaserScan | Header、角度/时间/距离范围及float序列 | 保留NaN/Inf及实际扫描约定，时间/单位/无效值显式处理 | 类型化连续数值缓冲区 |

原生字段构造器通过不等于消息语义有效。ROSIDL语法/字段约束、SDK资源准入、传感器业务校验是三个不同层次；普通ROS订阅不应隐式拒绝全部未知encoding，语义helper须明确适用profile。消息字节/元素数/队列/运行内存上限在真实负载确定后冻结，首轮功能样本规模（最大4MiB）不当作产品限制。

受检边界不直接暴露Rust私有Vec/String布局或裸指针。候选为opaque owner handle＋有界buffer view/copy＋显式close/generation事实；借用不能越回调/session生命周期。本机loan不可用（§10），零拷贝不能由原生库列出该功能推导。

## 4. QoS与运行语义

传感器流首候选best_effort＋keep_last，深度可配置但必须有界；具体profile依实际设备选择。结果/控制请求与传感器帧分开调度，不能被“只留最新帧”淘汰策略覆盖。

QoS不匹配、DDS历史/资源上限、本地ACE队列溢出、用户处理过慢分别报告。即使ROS层配置reliable，也不声称用户代码看到全部样本或跨publisher全局有序。transient_local晚加入必须独立验证，不由普通pub/sub成功推导。

有界队列的实测形态（reliable发布端一次突发50条、订阅端keep_last(2)且首条处理停顿60ms）：两次通过运行分别收到16条和26条，序号严格递增且最后一条为49。即“丢弃发生、保留最新”成立，但丢弃数量不固定，SDK不得向用户承诺收到全部样本或固定丢弃数。

正式SDK须明确原生executor与Auto/UI线程的交接、最大驻留消息数、唤醒/取消/退出join。原生进程fd/线程数稳定不替代未来AV回调安全验证，也不证明无内存增长（§9）。

## 5. 参数、任务和时间的选型限制

rclrs候选支持声明参数和参数服务；必须通过原生接口验证成功及类型拒绝。Humble的rclpy客户端便利API与新版本不同，测试/工具应按锁定版本使用实际参数服务，不能凭新版本示例假定API存在。

当前候选的use_sim_time为只读启动参数。启动时开启后可接收/clock，运行中切换不属于已验证能力。后续两种处理必须择一具名：公共SDK显式声明需重建node来切换时钟模式，或由原owner补足动态切换；不得把拒绝响应隐藏为成功。

ROS clock可暂停和回跳，服务deadline与关闭超时必须使用单调时钟。时间戳、接收时间及处理耗时分域记录。原生/clock随动与Action任务结果不能代替ACE scheduler/cancellation的正确性。

Action保留goal ID、接受/拒绝、反馈和最终状态；请求取消、取消被接受与终态canceled分别表达。§9的方向矩阵与取消差异说明：SDK必须区分“取消请求已被服务端接受”与“goal终态为canceled”，且后者取决于服务端实现。

## 6. Autonix部署候选与未证明项

发行权威为[Autonix ROADMAP](https://github.com/auto-stack/auto-os-distro/blob/main/ROADMAP.md)，其底座为NixOS＋COSMIC。A只读其正式路线和明确标为研究输入的plan-001-dev发行配置；分支源码不作为已交付依赖。

| 方案 | 可取之处 | 尚须关闭的条件 |
|---|---|---|
| 整体ROS node/host与其userspace放入锁定容器 | 不混用NixOS与Ubuntu动态库，可复用ROS发行依赖 | 发行owner准入OCI运行时、网络发现/localhost/跨机行为、设备权限/用户映射、GUI边界与升级恢复；锁digest和所有本地持久化路径 |
| 原生Nix封装ROS及全部依赖 | 与发行代际/依赖锁一体化 | 所选ROS包和Rust类型生成是否可复现、完整闭包/工具链、应用启动环境、更新回退和真实设备；不能只凭Nix命令可运行判可行 |
| 远端ROS＋本地操作入口 | 可保留现有机器人/采集节点 | 本地SDK/应用运行与可维护入口仍须验收，不能仅SSH代本地profile |

2026-11-12取得的只读证据：Autonix main ROADMAP blob `808985be33acfdb017356026a58309c9bbbac0ab`；main无flake.nix；研究分支plan-001-dev的flake.nix blob `7ce5260732006ae003e234932ec7fc2e05f0ff1e`、profiles/target.nix blob `5ba06a225fbe84a0d6067f0a7d2c9b990ca2a2e3`（锁NixOS26.05、COSMIC/VMware目标）。这些只说明发行底座与目标形态，不证明ROS容器或原生Nix安装可行。

2026-12-07补充（均为静态证据）：

- 本机仍是Ubuntu22.04.5而非NixOS；Nix 2.35.3位于 `/nix/var/nix/profiles/default/bin/nix`（15690个store项），只证明Nix可运行。`docker`/`podman`/`bwrap`/`proot`/`systemd-nspawn`/`qemu-system-x86_64`均不在PATH；未特权用户命名空间可用（`max_user_namespaces=63553`）。未安装任何运行时，未构建ISO。
- `auto-stack/auto-os-distro` 当前匿名访问返回404（raw连接被重置），无法重新核对ROADMAP/分支blob；本地 `D:/autostack/auto-os`（main `4abef0ad`，2026-12-07）是桌面OS仓而非发行仓：无ROADMAP.md、无flake.nix、无plan-001-dev分支。11-12的blob证据保留但本次未复核。
- 发行侧Autonix软件基线计划（auto-os `docs/plans/088-autonix-software-baseline.md`）仍为 `drafting`，其清单分类含environment/system-component与Nix映射，但全文没有ROS、容器或OCI条目；`docs/design/08-software-installation.md` 也没有ROS条目。即截至该提交，发行仓没有已提交的ROS profile/容器来源可供1007依赖。
- APT源显示 `ros-humble-ros-base` 候选版本 `0.10.0-1jammy.20261110.134139`，高于本机已装的 `…20260804.204550`。本任务不做全机升级；版本差异在冻结正式环境时必须记入身份。

结论不变且仍是部分完成：三种候选只有静态/推理性证据，没有任何真实Autonix安装、容器运行或设备运行结果。所缺候选为：发行owner的OCI运行时准入或ROS Nix封装来源、可安装镜像/VM、真实目标设备及其网络拓扑。这些缺口由1012承接，本计划不以静态证据报部署可行。

## 7. 后续进入与停止条件

依赖Auto、Linux ABI、自动binding或scheduler的代码接线归B；进入前核独立正式来源和用户授权。业务/设备、负载/阈值与Autonix候选未齐时保持pending，不借调整范围把研究结论提升为SDK正式支持。

设备未定时只做通用功能，不承诺采集频率、分辨率、目标架构或性能。

## 8. 官方示例库存与调用方向（T-A07）

来源为本机已安装的官方包，静态读取package.xml、share下IDL/文本定义与 `ros2 pkg executables`，未启动任何节点。结果：清单内22个包全部已安装，共86个可执行入口，解析出15个接口的IDL SHA256，2项未解析并如实保留。

| 接口 | IDL SHA256前16位 | 备注 |
|---|---|---|
| std_msgs/msg/String | 2430b924c189af7e | talker/listener载荷 |
| std_msgs/msg/Empty | 34e0af8a7d5cafe3 | |
| std_msgs/msg/Int32 | ac59bd99bc40e847 | |
| example_interfaces/srv/AddTwoInts | a201054fdd22d14d | `sum` 为int64 |
| action_tutorials_interfaces/action/Fibonacci | 316f02af5a368529 | 反馈字段 `partial_sequence` |
| turtlesim/msg/Pose | 119f8486459ecd66 | 仅接口 |
| turtlesim/msg/Color | 7a50ce4dc6344907 | 仅接口 |
| turtlesim/srv/Spawn | 2d5a9b2e7865d858 | 仅接口 |
| turtlesim/srv/Kill | a0212cd62664f378 | 仅接口 |
| turtlesim/srv/SetPen | 8dd9c9132961b61c | 仅接口 |
| turtlesim/srv/TeleportAbsolute | e926603663c26f64 | 仅接口 |
| turtlesim/srv/TeleportRelative | 699cc2ffed2a9e05 | 仅接口 |
| turtlesim/action/RotateAbsolute | 7190b64cef884832 | 仅接口 |
| sensor_msgs/msg/Image | dde7d9be35042ee8 | |
| sensor_msgs/msg/PointCloud2 | 460adce566a99db3 | |

包版本：demo_nodes 0.20.9、examples_rclcpp/py 0.15.5、action_tutorials 0.20.9、turtlesim 1.4.3。未解析项：`turtlesim/srv/Reset` 在Humble的share下不存在（库存清单里这个名字是误列；turtlesim二进制里有名为 `reset` 的服务回调，其接口类型本次未核对，留B05冻结）；`test_msgs` 未安装（不为此全局安装）。

调用方向与停止点：

| 官方对端 | headless | 原生覆盖 | 停止点 |
|---|---|---|---|
| demo_nodes_cpp `add_two_ints_server` / `add_two_ints_client` | 是 | Rust客户端→官方服务端、官方客户端→Rust服务端：均已运行（§9） | |
| action_tutorials_py / _cpp `fibonacci_action_server` / action_tutorials_cpp `fibonacci_action_client` | 是 | Rust客户端→官方服务端、官方客户端→Rust服务端：均已运行（§9） | 官方带取消的 `examples_rclcpp_minimal_action_client` 对Rust服务端报“不可用”（见§9观察7） |
| demo_nodes_py `talker` / demo_nodes_cpp `listener` | 是 | Rust订阅←talker、Rust发布→listener：已运行 | |
| turtlesim_node、turtle_teleop_key | 否（Qt5 GUI/键盘） | 仅接口库存 | 未启动。turtlesim Pose/Spawn/RotateAbsolute的原生运行必须先有具名运行环境与授权，本次不以offscreen等方式绕过 |
| rosbag2、lifecycle、quality_of_service_demo、composition等 | 部分为CLI | 未运行 | 仅列入库存，不宣称覆盖 |

原生Rust客户端接官方服务端不是Auto SDK证据；本节只冻结“包/可执行/接口身份/方向”输入，供B05形成有限切片。

## 9. 反向互操作观察（T-A03）

Rust原生节点（rclrs 0.8.0）对独立官方headless对端。oracle为独立rclpy进程，负责启动/终止官方进程并独立观察talker计数、action反馈与listener标准输出。官方可执行文件直接以独立会话启动并按进程组终止：早先经 `ros2 run` 包装启动时，中断包装进程会留下孤儿节点，三组孤儿并存曾造成“反馈三倍、取消被其他实例吞掉”的假象，已清理并加前置检查（发现残留即拒绝运行）。

通过项（最终通过运行16项=15项pass＋1项observed）：

- Rust客户端→官方 `add_two_ints_server`：`[42, -12, 2147483647]`。
- 不存在的服务：轮询1.5秒内始终未就绪，未发起调用，无挂起。
- Rust客户端→官方py fibonacci服务端：`Succeeded`，结果 `[0,1,1,2,3]`，收到3条反馈。教程循环从i=1开始发布，order=4本来就只有长度3/4/5三条反馈；连接更早的Python订阅者也只看到这三条，即反馈全量送达。
- Rust客户端→官方cpp fibonacci服务端：`Succeeded`，取消请求返回 `Accept`（应答延迟约2ms），终态 `Cancelled`。
- Rust订阅←官方talker：计数连续递增；Python独立订阅看到39个连续计数。
- Rust发布→官方cpp listener：官方listener标准输出打印5/5条。
- 有界队列负控、80轮创建/销毁、5次额外context：见§4与本节下方。

观察项（不是失败，也不是已解决）：

1. **首个goal请求可能无应答。** 到达该腿的12次运行中有8次，进程内发往官方py服务端的第一个goal请求在8/20/90秒预算内没有收到goal响应；重发后被应答。服务端日志显示首个goal照样被执行，因此重发会造成服务端重复执行。官方cpp服务端在有记录的至少8次运行中首次请求全部应答。rclrs 0.8对goal/result请求没有超时也没有重试，SDK必须自带deadline与重试/幂等策略；`server_is_available()==true` 不保证反向发现已完成。
2. **取消是否生效取决于服务端。** 官方py服务端使用同步execute回调阻塞单线程executor：执行中发出的取消请求在goal结束时才被处理，约10.0–10.1秒后返回 `GoalTerminated`（rclrs `is_accepted()==false`），终态 `Succeeded`。官方cpp服务端可即时取消。SDK必须分别表达“取消被接受”“goal已终止无法取消”和终态，不能把发出取消等同于取消成功。
3. **重映射action名的异常未定根因。** 以 `-r fibonacci:=/x` 重映射官方py服务端时，`server_is_available` 恒为false且goal请求无应答（3次尝试）；默认action名下正常。本次改用默认名并顺序切换服务端规避，原因留待B05用非教程服务端复核。
4. **图缓存有滞后。** 服务端切换瞬间可用性查询仍报告旧实例，必须先等旧实例消失再等新实例。
5. **资源终态有限。** 80轮“建节点＋pub/sub/client/service/action client/action server＋两种析构顺序”后fd数21→21、线程13→13；5次额外context初始化/销毁后同样不变，主context仍可用。VmRSS从约28MB升至35–37MB：fd/线程不泄漏已核，内存增长是否为分配器/DDS历史驻留未定，不据此宣称无内存泄漏。
6. 首轮前向探针（Rust服务端＋Python客户端，14项）当日重放通过，结果文件SHA256与11-12记录一致（`79eefa89…`）。

7. **官方客户端→Rust服务端两条方向通过。** 官方 `add_two_ints_client` 得到 `5`（Humble该客户端发2+3）；官方 `fibonacci_action_client` 收到10条反馈和结果 `0 1 1 2 3 5 8 13 21 34 55`（Humble该客户端写死order=10，`-p order:=5` 被忽略），Rust侧记录goal终态succeeded、外部停止后进程exit 0。**未解决：** 官方带取消的 `examples_rclcpp_minimal_action_client/action_client_not_composable_with_cancel` 在3次运行中都报“Action server not available after waiting”，而同样用rclcpp的 `fibonacci_action_client` 能连上同一Rust服务端。对照实验：该客户端对官方cpp和官方py fibonacci服务端同样报“not available”（`logs/control-cancel-client.json`），因此失败在该示例或本机环境，不在Rust服务端；具体原因未查，“官方客户端取消Rust action”这条方向仍未验证。

未测方向与范围：官方客户端取消Rust action服务端（见观察7）；长稳、饱和、真实设备性能；内存泄漏剖析；进程内重复close（Rust所有权下无法对同一句柄二次释放，AV侧仍需单独验证）；`use_sim_time` 运行期切换。

## 10. 传感器数据路径的原生计量（T-A08）

目的：在原生rclrs边界上确认每种表示的payload复制次数，并证明计量手段能被“受控多复制一次”检出（DP-01/06/07的原生部分）。这不是ACE/AV/A2R证据，也不设性能阈值。

计量方法：探针自带计数分配器，统计Rust侧不低于payload一半大小的分配次数与字节数。C库内部（rmw、typesupport、FastDDS反序列化）的分配不经过Rust分配器，对该计量为**unknown**，不记0。每个尺寸由独立rclpy进程发送20条，校验和逐条核对（全部一致）。尺寸64KiB/1MiB/4MiB。

接收方向（Python发布→Rust订阅，best_effort、keep_last 4），每条消息Rust侧payload分配次数：

| 表示/回调 | 64KiB | 1MiB | 4MiB | 说明 |
|---|---|---|---|---|
| idiomatic `Image` | 1.0 | 1.0 | 1.0 | 生成代码 `data: msg.data.into_iter().collect()`：新分配Vec并逐元素拷贝，不是memcpy路径 |
| `Box<Image>` | 1.0 | 1.0 | 1.0 | 与上相同 |
| RMW原生 `rmw::Image` | 0 | 0 | 0 | 不转换，直接读C序列 |
| 负控：idiomatic＋显式多复制一次 | 2.0 | 2.0 | 2.0 | 计量增量可见 |
| 负控：RMW原生＋显式多复制一次 | 1.0 | 1.0 | 1.0 | 计量增量可见 |
| loan回调 `ReadOnlyLoanedMessage<Image>` | 不支持 | 不支持 | 不支持 | `rcl_take_loaned_message` 返回Unsupported（`Loaning is not supported, at rmw_take.cpp:493`），错误从spin抛出、进程非零退出，未交付数据 |

loan能力矩阵：`rmw::Image` 与POD类型 `rmw::Vector3` 的 `can_loan_messages()` 均为false，`borrow_loaned_message()` 均返回 `RCL_RET_UNSUPPORTED`。idiomatic类型不是 `RmwMessage`，loan API在类型层面不可用。即在本机rmw_fastrtps_cpp下，“不支持”腿得到具名、fail-closed的证明；owned路径是唯一可用路径。未启用Data Sharing或改系统配置。

发布方向（Rust发布→Python订阅）：idiomatic与RMW原生两种构造的Rust侧payload分配均为每条1.00次，即只有应用自己的暂存缓冲；随后向C序列的转换在C侧分配，该复制对本计量为unknown。静态事实是两条路径都再发生一次逐元素拷贝（`From<Vec<T>>`→`from_iter`，或 `From<&[u8]>`→`clone_from_slice`）。

数据保真的独立验证范围：接收方向三个尺寸全部由Rust探针校验和核对通过；发布方向只有64KiB在全部5个通过模式中被Python oracle独立收到并核对（两种发布各10/10），1MiB与4MiB的发布保真未被独立验证（oracle未收到，原因未查明），记为unknown。

其他未计量项（均为unknown）：序列化/反序列化次数与字节、RMW/共享内存传输复制、队列驻留/丢帧/延迟、峰值资源。未加节拍的best_effort发送在1MiB/4MiB分别只送达约7–14条/20，这是功能观察，不是吞吐结论。

对SDK合同的含义（候选，待B05/B03冻结）：在rclrs这条provider上，“最多一次物化”的目标若采用idiomatic表示则接收窗口内已经用掉一次（且是逐元素拷贝），FFI/队列再到Auto侧就没有余量。满足§12.4的方向是provider内部保持RMW原生表示、经只读视图直接暴露给受检边界，显式物化才复制。该结论依赖本机计量，换RMW/版本必须重测。观察值不用于倒设性能阈值。

## 11. B进入门核查事实（2026-12-07，只读）

本节只记录已核实的来源身份与缺口，不表示B已获授权或已实施。

- tag `v0.6-ACE-M1`=`b923362f47`（2026-11-13）。967/968/969/978的落主提交分别是 `d9439e32af`、`2fe30f52f1`、`6fd48b4f1c`、`b8f80afcf`，全部是master祖先，但都在M1 tag之后（位于 `v0.6-ACE-M2`=`58a1046b52`，2026-12-07）。即“tag身份＋已审已落主来源”两项事实成立，依据应是master/M2而非M1 tag本身。
- 已交付且本包可消费的部分（规范见 `docs/specs/ace-migration/m2-host.md`、`m2-scheduler.md`、`m2-build.md`，`docs/specs/auto-abi/windows-x64-v01.md`）：`use.rs <provider>` 前门与 `auto-bindgen` 自动binding/shim；同步逐调用FFI，标量/借用文本视图/`{ptr,len}`缓冲/不透明句柄；逐调用同步回调；`form=complete_async` 完成端口（值仅I32/Status）；`task`/`on` 协作调度、有界邮箱、`sleep`、有序停止；可重定位SDK构建（`ac-build`）。
- 本包B批需要但没有正式交付来源的能力（B待办，owner不在本计划）：
  1. 外部线程回调进入Auto：规范为具名拒绝（“不保存、不跨线程/代际”），ROS executor线程的订阅/服务/动作回调无法直接进入宿主。
  2. 语言级等待外部事件：只有 `sleep` 与任务应答端口；完成端口载荷只有I32/Status，且调度器opcode对完成端口的消费在代码中未能核实（UNVERIFIED）。
  3. 可跨语句/跨await保活的大容量只读缓冲视图：现有借用仅限逐调用、不可逃逸，输出帧处于1MiB量级运行预算内；没有provider持有、代次受限的载荷视图。这正是§10结论所需的表示。
  4. Linux上使用原生FFI的ACE程序构建/运行：provider装载与宿主facade为 `#[cfg(windows)]`，`ac-build` 没有Linux目标；Linux证据是脚本级交叉编译加远端运行，musl cdylib用例NOT_RUN。
  5. ROS2 provider/接口生成面：仓内零实现，只有Design57规划文本。
- 依计划§2的A停止条件，上述缺口记为B待办并停止B腿；B的进入条件因此从“核来源”变为“等待这些能力的已审已落主来源”。本计划不在ROS包内旁路补ACE能力。
