# ROS 2 节点、任务和消息生命期

来源为 PLAN-1009 SD-01 与 SD-DATA，独立 SDK auto-ros2 69288de。平台沿用 [1007 合同](platform-and-provider.md)，[1008 接口生成](interfaces-and-type-support.md)提供类型与布局。示例与重放见 SDK README.md、runtime.md。

## 节点和事件

通过 tools/build-runtime 在 Humble overlay 上预构建 ros-host 与自动生成的 Linux F0 shim。fixtures 下的普通 Auto 程序由 ACE scheduler、AV 与受检外部完成端口运行。节点各自持有 context、执行器及注册端点。参数初值来自声明或启动覆盖，整数变更校验后发 ParameterEvent。use_sim_time 只在启动时设置。ROS 时间允许暂停或回跳，本地等待使用单调时间。支持 namespace、remap、图查询、日志、定时器、best effort / reliable 与 volatile / transient local，keep-last 深度 1..256。DDS 匹配数、等待超时和应用队列丢弃分别观察。

Rust Session 以 MessageIDL、ServiceIDL、ActionIDL 接受原生类型。Auto 公开切片为 Image、PointCloud2、Sample 的 delta/offset、Scale、AddTwoInts 与 Measure。异步入口返回整数事件，成功的值句柄再取 i64，失败返回负状态，读取前检查句柄。请求不自动重试，超时 -110 表示远端结果未知。Goal UUID 关联反馈和终态，取消确认不代表终态。原生 server 控制拒绝、取消及与成功竞争的结果，Auto Measure server 接受取消。官方完整样例另见专项路线。

## 资源、拒绝与计量

执行器只向本代次端点投递，Auto 通过 .wait 恢复。服务及动作请求使用独立队列，传感器队列按帧数与字节数淘汰或拒绝。最多 16 个 Auto 节点、每节点 256 个句柄和 256 个端点、64 个并发等待。关闭停止准入、排空帧、join 执行器，超时或仍有持有者报告 -16，可重试关闭。旧代次、错类型或失效访问返回 -12，已关闭返回 -1。显式停止和重建，不承诺透明热更。

按会话最多 64 MiB / 256 帧。直接持有 RMW sequence，实际切片只在同步调用内可用。Auto 的 ros_receive 使用 ACE EventView 传四字节小端 owner 描述符，取消、迟到和关闭描述符均由 ACE 调用归还。关闭描述符前可显式保留独立句柄。ros_row_sum 直接从 owner 同步借读，不导出借用票据。跨挂起只保留 owner 并重新借用。禁用保留时仅显式授权才物化一次，后续重用副本，仅借用时 -95。独占输出提交前的类型校验失败保留原值，交给传输后即使失败也消费，写入已转移缓冲区返回 -32。最后一次释放结清驻留。ros_stat 给出副本、驻留、释放、Sample 队列拒绝、帧错布局和超预算计数，ros_meter 统计 Rust 分配与批读调用。原生 C 分配、DDS 编码成本未知，Humble Fast DDS 不使用 loan。无设备、GUI 或生产实时保证。

## 生成的标量与字符串 Topic（PLAN-1340）

对普通标量和文本记录，`endpoints.json` 的 operations 列出生成操作。别名为 Chatter 时，`Chatter_publisher`、`Chatter_subscription` 返回不同的端点类型。先检查 key 为正。flags 的低两位分别选择可靠、瞬态本地，默认深度 3，带 `_with_depth` 的形式指定 1..256。话题名、命名空间与 remap 在运行时解析。`Chatter_wait_match` 给出当前匹配数或负错误码。`Chatter_publish` 要求对应包的名义记录，返回 0 表示原生发送成功，不保证已被消费。

`Chatter_receive` 内部用 ACE .wait 等待，返回含 status 和 value 的记录。仅在状态为 0 时使用值。`Chatter_dropped` 给出队列满时拒收的新样本数。等待上限入参为 1..30000 毫秒。发布和订阅均检查会话及实际原生类型，节点和句柄编号不复用。注销句柄不会立即从原生图删除端点，底层资源跟随会话关闭。

发送逐字段校验后才提交，失败撤销暂存。接收保留带长度的 RMW 原值，按实际字节检查 UTF-8、内嵌零和声明限制，单串最多 65536 字节。非法布局 -74，超界 -34。宽标量使用原生值传递，16 位整数沿用 RosI16 和 RosU16。每个会话的记录与帧共用 256 份和 64 MiB 账本。`ros_live` 和 `ros_bytes` 可观察当前余额，覆盖 SDK 持有的消息体与文本字节，不计 DDS、原生交付前分配、管理结构和独立 Auto 值。仍受 ACE 单次调用与整次运行的 Foreign 字节上限约束。

普通接收的临时凭据使用五字节只读描述符，前四字节为小端绝对值，末字节表示负状态。成功时生成函数取值并复核状态，再归还描述符。文本已经独立，可继续使用。取消、迟到、未取和正常释放走同一回收入口。持有时关闭返回 -16，停止准入，待归还后可再次关闭。该合同与 v1 传感器的四字节描述符分开。

## 生成的类型化 Service（PLAN-1342）

工程锁选择 srv 的 client、server 或两者。每个分段按 [PLAN-1341 普通记录](interfaces-and-type-support.md) 原则校验，包括空记录、嵌套值与集合。以 Sum 为别名时，`Sum_client`、`Sum_server` 接收节点和服务名。解析命名空间和重映射后使用原生服务，正 key 表示创建成功。以下语义适用于 ros2-humble.v2。

- `Sum_call(ep, request, ms)` 在本地等待，`Sum_begin` 与 `Sum_wait` 支持先发多笔再分别取回。每笔有独立原生 client、请求标识、挂起键和完成票据，等待键绑定节点和端点，只能领取一次。超时 1..30000 ms，-110 表示本地截止时远端状态未知，不自动重试。正常业务值可为负数。仅在 status 为 0 时使用 value。
- `Sum_take(ep, ms)` 取得原生 Request 与 right，`Sum_reply(ep, right, response)` 按节点、服务实例和分段核对。提交前校验失败保留应答权，合法提交消费一次。本地执行器领取应答后返回 0，不保证远端接收。重复、旧权、跨服务 -12。未领取的票据被取消会交还其中的权利。已领取者须作答或 `Sum_abandon(right)`。
- 每个服务最多 4 个已准入回调任务，包含排队、处理中与待交付应答。超量触发者至多再占 1 个拒绝任务，常规驻留共用会话限额。超量 -34、遗弃 -107 或不可处理的请求会立即撤下该服务并排空未答权，下一次取件报告原因。不会合成默认响应，远端按自己的截止处理。显式关闭由节点所有者负责，服务可重新绑定。服务注册使用节点的 256 项预算，已注册名额随会话释放。
- 有界性依赖 rclrs 0.8.0 BasicExecutor。服务卸载移除 WaitableLifecycle；失去应答通道的任务不再登记 waker，执行器释放任务。升级前必须用 `tools/check-typed-services` 复核关闭前的任务归还、图消失和同名重建。传感器拒新不驱逐服务应答。

`Sum_begin` 在启动原生请求前占用 provider 共用的 64 个并发等待名额之一，满时 -34。等待中的同笔请求只占一个名额。未挂接等待的在途请求在本地截止、释放键或返回后归还名额，未取结果仍受会话预算限制。`Sum_abandon` 先检查服务实例和应答权，错权 -12，不释放无关资源。关闭时停止未答任务，未领取的凭据仍须归还再重试关闭。

## 生成的类型化 Action（PLAN-1343）

选择 action 的 client、server 或两者。类型由包、接口名和 Goal、Feedback、Result 共同确定。相同短名和字段不允许相互代用。以下以别名 Fib 说明 ros2-humble.v2。

- 用 `Fib_client(node, name)` 绑定。`Fib_start(ep, goal, ms)` 等到受理才返回正键，拒绝 -13。目标持有端点身份和原生 UUID，`Fib_uuid(g)` 可查。`Fib_feedback(g, ms)` 与 `Fib_result(g, ms)` 只在 status 为 0 时读 value。`Fib_dropped(g)` 是 SDK 深度 4 队列拒新的累计数。后台独立排空上游，不限制 DDS 和 rclrs 0.8 的无界原生反馈队列。结果与取消回执走独立通道。
- `Fib_cancel(g, ms)` 发出请求，返回 1 要求原生码成功且单目标列表非空，0 表示未确认，负数为错误。Humble 的 rclpy 即使拒绝也可能保留成功码。终态只按实际 Result 判断，terminal 为 4 成功、5 已取消、6 中止。受理、取消及等待均使用本地截止，-110 无法推断远端状态。结果等待超时可再等，成功领取一次后不得重复。`Fib_release(g)` 释放本地目标，无自动重发或自动取消。
- `Fib_server(node, name)` 每实例最多一个待决或执行中目标，忙拒新。`Fib_take(ep, ms)` 读出 Goal 和一次决策权。`Fib_reject(right)` 或 `Fib_accept(right)` 决策后，仅受理者可用原权调用 `Fib_publish_feedback(ep, right, feedback)`。原生执行器接受执行中的取消，`Fib_cancelling(right)` 返回 1 后提交 `Fib_cancelled(ep, right, result)`。正常完成用 `Fib_succeed`，业务中止用 `Fib_abort`。只有执行器完成转换才回执，重复结束和终态后反馈 -12。本地命令 500ms 未确认即废弃权利，远端未知。遗弃待决权会拒绝，遗弃已受理权可由原生回调以默认结果中止，业务应显式结束。
- 负控与回环验证见 SDK `tools/check-typed-actions`。取消拒绝由独立 rclpy 策略发出。生成服务端仅支持上述单目标和自动接受取消策略。

目标句柄的生成名为 `Fib_GoalHandle`。省略别名时用完整接口名前缀，避开 `_Goal` 记录。终态已就绪但驻留预算或句柄耗尽时返回 -34，归还资源后仍可重取。释放本地目标时停止并等待反馈任务和原生等待引用退出。

## 生成记录中的大载荷（PLAN-1344）

Image、PointCloud2 的 data 及声明达到 65,536 项的适用数值块由表示表选择视图。短消息保持同一类型。单值嵌套记录、请求、响应、目标、反馈和结果可携带视图，定长内联数组达到视图阈值时不能同址交接。此类数组和重复记录内部需要视图时生成器报字段路径和 `unsupported-operation`。顶层图像支持去行尾填充的行读，顶层点云按端序读指定字段第一分量。普通块以字节偏移读写，每次最多 16,384 个 int 元素，仍受 Foreign 每次与每轮总量约束。

生成的 `RosImageView`、`RosCloudView` 和 `RosNumericView` 携带 owner 键、节点代次、零偏移和字节长度。接收事务完成后才能保留。所有字段共享外层原生记录和一次驻留计费，释放任一原始视图同时撤销同组借用，旧键 -12。等待前用相应的 `ros_*_retain` 另取正键，之后通过 `ros_*_view` 重新借读并独立释放。模式 0 要求同址共享，禁用时报 -95。模式 1 可在禁用时物化一次，模式 2 显式复制整个原生记录。Topic 的 `*_forward` 从合法只读 owner 发送原始记录，SDK 路径无需重新编码。

新写端按字段入口用元素数申请独占原生缓冲，预检全部字段后一次性交接。错型、布局或范围在交接前失败可修正，交给发送端后即使传输失败也不能重写，旧写 -32。目标发送前预留 UUID，结果入表成功才放弃目标缓存。草稿、暂存和原生记录同用 64 MiB、256 份会话预算，接管计费随缓冲迁移。持有时关闭 -16，归还后可重试。原生 C、RMW 和 DDS 内部复制及分配未知。见[复审记录](../../reviews/plan-1344.md)。
