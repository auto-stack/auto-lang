# ROS 2 接口生成与类型支持

归属为独立产品仓 `auto-ros2`，对应 PLAN-1008 的 SD-01 和 SD-DATA。语言仓的 ACE 负责执行 Auto 源，不链接 ROS。

## 入口与身份

在已 source 的 Humble x86-64 glibc 环境中，从 SDK 根运行
`python3 -m auto_ros2.schema -o "$OUT" example_interfaces/srv/AddTwoInts sensor_msgs/msg/Image`。
自定义接口先用 colcon 安装，再 source 对应 overlay。生成器按 ament 包索引找输入。Humble 的 rosidl_adapter 解析源声明，rosidl_parser 交叉核对 IDL 结构、字段、宽度、常量、默认值及边界。输入版本见[官方输入](official-example-input.md)。

一个目录含 `interfaces.at`、`bindings.rs` 和 `schema.json`。接口身份由包名和种类、声明、IDL、package.xml、传递依赖、生成器、表示规则、目标和原生类型支持共同确定。调用者从工程锁提供预期身份，`auto_ros2.schema.admit` 核对当前依赖闭包及缓存文件。包名不同的 Fibonacci 即使同名也不可互换。更换 Vector3 影响 Twist，不改变 AddTwoInts 的身份。

## 值与显式序列化

小消息使用原生 Auto `type`。服务分别生成 Request、Response，动作分别生成 Goal、Result、Feedback。保留 i/u 8、16、32、64 位、f32/f64、bool、Str 和嵌套记录。ACE 聚合模式缺 i16/u16，RosI16 与 RosU16 分别用 lo u8 配 hi i8 或 hi u8，ros_i16/ros_u16 转为 int 参与计算。原生与 CDR 保留 16 位。常量用返回声明类型的无参函数。普通数组与序列映射为 List，定长、上限和默认值由声明约束，绑定在边界检查。空消息在 ROSIDL 中有一个占位字节。

`auto_ros2.cdr.Binding` 面向显式 CDR1 小端交换，输入记录或带类型、分段、编码身份的 Serialized。原生 RMW 视图不能直接作序列化输入。大字段解码为连续只读 memoryview，显式重新编码分配新消息，原样转发可保留原 Serialized。字符串为无内嵌 NUL 的 UTF-8，依据声明限制字节，默认 65536 字节。普通数组和序列累计 65536 项，消息上限 64 MiB。拒绝 wstring、其他未支持 IDL 形态、缺失依赖、截断、错身份和超预算。保留字段值和有效载荷字节，CDR 对齐字节无值语义。

## 批量读取

Image 和 PointCloud2 的 data 由声明固定为视图。生成的 Rust `view_image`、`view_cloud` 接受 RMW 消息引用和 owner 身份，检查代次、宽高、步长、编码、长度及字段范围。Image 接受 mono8、mono16、8UC1、16UC1、rgb8、bgr8、rgba8、bgra8 和 32FC1。点云支持 PointField 1 至 8，最多 256 个不同名字段。

`block` 借用含行填充的连续字节，`row` 只返回该行的有效部分。`column` 在调用者提供的 f64 切片中写入指定分量，按消息字节序读取，允许合法非对齐偏移。达到 65536 元素的定长或有界数值数组采用 NumericView，通过受检范围借用原始元素。布局层不延长原生消息寿命。会话持有、跨挂起重借、转移与复制计量由运行时负责，平台预算见[平台与 provider](platform-and-provider.md)。

## 按工程选择角色（PLAN-1339）

`auto_ros2.endpoints` 从应用包同级 `ros2.bindings.json` 读取 version 1 和非空 interfaces 数组。每项使用完整 type、可选 as 及非空 roles。消息支持 publisher、subscription 两种角色声明，服务和动作支持 client、server。拒绝非法组合、重复项、ACE 关键字和生成名冲突，别名错误标出清单位置及接口全名。每个根包须在 package.xml 声明 depend 或 exec_depend。传递依赖仅生成数据类型。

`init` 初建 `ros2.bindings.lock`，`check` 核差异，`update` 显式更新。锁含排序后的选型、现有接口身份闭包和原生 Rust 输入摘要。按 AMENT_PREFIX_PATH 首个 Rust 包选择，所需 Rust 包与 ament 索引必须来自相同前缀。角色变化不修改数据类型本身的身份。生成的 endpoints.json、endpoints.rs、endpoints.at 绑定同一构建。可声明范围与实际可调用范围见[工程规范](ace-tooling-and-packaging.md)。
