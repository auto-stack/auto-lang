# ROS2 SDK：原生provider与传感器数据边界合同

2026-11-12 · proposed r1 · PLAN-1007 revision 2 / A批研究产物。只定义候选方案和后续准入条件；未合并，不声明Auto SDK或ACE接入已交付。共享计划与验证摘要位于主检出 `docs/plans/1007-ros2-sdk-platform-and-provider-contract.md`；原始探针/源码/日志在该计划唯一材料scope，不进入本目录。

## 1. 当前决定与适用范围

用户选定方向为传感器采集与数据处理，设备未定，先覆盖通用数据路径。以已有WSL Ubuntu22.04/Humble/x86_64/FastDDS作为提前功能实验环境；尚不冻结正式ROS发行版、目标架构、设备或产品预算。

rclrs 0.8.0保留为首选候选，原生接口采用ros-env 0.3.0/rosidl_runtime_rs 0.7.0。它们属于Rust客户端及原生类型支持，不能因此宣称ACE自动binding、Linux ABI、Auto资源或AV/A2R运行可用。正式选型须在1007-B核对M1正式tag及967/968/969/978所需正式接口之后完成。

不改变ACE核心、标准库、根Cargo依赖或固定测试组；不创建产品SDK仓；不消费未合入M1/M2分支；不承接945–948的任何前探。当前分支成果不得作为1008–1012的已交依赖。

## 2. 分层与类型身份

候选数据流：ROSIDL接口包→原生类型支持→rclrs provider→受检宿主边界→Auto类型/有界缓冲区→用户处理函数。A只验证前三层及设计边界；实际Auto类型生成属于1008，资源/异步接入属于1009/ACE原owner。

类型身份至少包含ROS发行版、接口包版本/IDL内容hash、依赖闭包、原生类型支持生成器、Rust runtime/client版本、目标triple及generator版本。不能只记录消息短名；不同包中的Fibonacci反馈字段可能分别命名为sequence或partial_sequence，生成器必须读取实际接口。

现有Humble环境提供发行包管理的Rust消息产物和rosidl_generator_rs。正式安装recipe必须声明这些依赖并核对可用性；不能假定所有仅安装ROS基础库的环境都具有相同产物。ros-env依AMENT路径发现生成的Rust接口，SDK构建缓存必须包含相应来源身份。

## 3. 传感器数据合同候选

| 数据形态 | 字段/结构保真 | 业务辅助层额外责任 | 默认数据路径 |
|---|---|---|---|
| Image | Header、height/width、encoding、endianness、step、uint8序列 | 检验消息预算与step×height、encoding/stride语义及溢出；不能无依据假定每像素一字节或无padding | 连续byte缓冲区，先显式复制并计量 |
| PointCloud2 | Header、height/width、PointField、point_step/row_step、endianness、uint8序列、is_dense | 检查每field的datatype/count/offset范围、布局与row padding；允许有组织点云与有效padding，不错误强制紧密布局 | 原始bytes＋布局描述，避免逐点动态对象展开 |
| Imu | Header、四元数/向量、固定协方差数组 | 保留未知协方差等原消息约定，单位/坐标依项目合同，不能擅自填零当有效值 | 类型化固定数值结构 |
| LaserScan | Header、角度/时间/距离范围及float序列 | 保留NaN/Inf及实际扫描约定，时间/单位/无效值显式处理 | 类型化连续数值缓冲区 |

原生字段构造器通过不等于消息语义有效。ROSIDL语法/字段约束、SDK资源准入、传感器业务校验是三个不同层次；普通ROS订阅不应隐式拒绝全部未知encoding，语义helper须明确适用profile。消息字节/元素数/队列/运行内存上限在真实负载确定后冻结，首轮功能样本规模不当作产品限制。

受检边界不直接暴露Rust私有Vec/String布局或裸指针。候选为opaque owner handle＋有界buffer view/copy＋显式close/generation事实；借用不能越回调/session生命周期。loaned/零拷贝是后续实测优化，不能由原生库列出该功能推导全链零拷贝。

## 4. QoS与运行语义

传感器流首候选best_effort＋keep_last，深度可配置但必须有界；具体profile依实际设备选择。结果/控制请求与传感器帧分开调度，不能被“只留最新帧”淘汰策略覆盖。

QoS不匹配、DDS历史/资源上限、本地ACE队列溢出、用户处理过慢分别报告。即使ROS层配置reliable，也不声称用户代码看到全部样本或跨publisher全局有序。transient_local晚加入必须独立验证，不由普通pub/sub成功推导。

正式SDK须明确原生executor与Auto/UI线程的交接、最大驻留消息数、唤醒/取消/退出join；A原生进程正常退出不替代未来AV回调安全、重复close或进程内无泄漏验证。

## 5. 参数、任务和时间的选型限制

rclrs候选支持声明参数和参数服务；必须通过原生接口验证成功及类型拒绝。Humble的rclpy客户端便利API与新版本不同，测试/工具应按锁定版本使用实际参数服务，不能凭新版本示例假定API存在。

当前候选的use_sim_time为只读启动参数。启动时开启后可接收/clock，运行中切换不属于已验证能力。后续两种处理必须择一具名：公共SDK显式声明需重建node来切换时钟模式，或由原owner补足动态切换；不得把拒绝响应隐藏为成功。

ROS clock可暂停和回跳，服务deadline与关闭超时必须使用单调时钟。时间戳、接收时间及处理耗时分域记录。原生/clock随动与Action任务结果不能代替ACE scheduler/cancellation的正确性。

Action保留goal ID、接受/拒绝、反馈和最终状态；请求取消、取消被接受与终态canceled分别表达。原生Rust服务端与Python客户端的有限探针不代表Rust客户端、所有竞争状态或真实传感器业务均覆盖。后续测试矩阵必须标方向，不能用单向结果核销完整SDK。

## 6. Autonix部署候选与未证明项

发行权威为[Autonix ROADMAP](https://github.com/auto-stack/auto-os-distro/blob/main/ROADMAP.md)，其底座为NixOS＋COSMIC。A只读其正式路线和明确标为研究输入的plan-001-dev发行配置；分支源码不作为已交付依赖。

| 方案 | 可取之处 | 尚须关闭的条件 |
|---|---|---|
| 整体ROS node/host与其userspace放入锁定容器 | 不混用NixOS与Ubuntu动态库，可复用ROS发行依赖 | 发行owner准入OCI运行时、网络发现/localhost/跨机行为、设备权限/用户映射、GUI边界与升级恢复；锁digest和所有本地持久化路径 |
| 原生Nix封装ROS及全部依赖 | 与发行代际/依赖锁一体化 | 所选ROS包和Rust类型生成是否可复现、完整闭包/工具链、应用启动环境、更新回退和真实设备；不能只凭Nix命令可运行判可行 |
| 远端ROS＋本地操作入口 | 可保留现有机器人/采集节点 | 本地SDK/应用运行与可维护入口仍须验收，不能仅SSH代本地profile |

本机WSL是Ubuntu，安装Nix不使其成为Autonix。当前未发现本机docker/podman/proot/bwrap/qemu-system-x86_64命令，也未验证其他机器/虚拟机中的运行时。故本轮只交部署候选和缺口，不宣布容器或Nix原生profile已跑通；不为此全局安装运行时、构建ISO或修改发行配置。

## 7. 后续进入与停止条件

继续A可完成：原生客户端反向互操作、消息队列/资源/重复创建关闭的具名反例、必要原生接口样本。设备未定时只做通用功能，不承诺采集频率、分辨率、目标架构或性能。

依赖Auto、Linux ABI、自动binding或scheduler的代码接线归B；进入前核独立正式来源和用户授权。业务/设备、负载/阈值与Autonix候选未齐时保持pending，不借调整范围将研究结论提升为SDK正式支持。
