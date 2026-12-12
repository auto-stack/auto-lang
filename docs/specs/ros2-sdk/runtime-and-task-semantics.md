# ROS 2 节点、任务和消息生命期

来源为 PLAN-1009 SD-01 与 SD-DATA，独立 SDK auto-ros2 69288de。平台沿用 [1007 合同](platform-and-provider.md)，[1008 接口生成](interfaces-and-type-support.md)提供类型与布局。示例与重放见 SDK README.md、runtime.md。

## 节点和事件

通过 tools/build-runtime 在 Humble overlay 上预构建 ros-host 与自动生成的 Linux F0 shim。fixtures 下的普通 Auto 程序由 ACE scheduler、AV 与受检外部完成端口运行。节点各自持有 context、执行器及注册端点。参数初值来自声明或启动覆盖，整数变更校验后发 ParameterEvent。use_sim_time 只在启动时设置。ROS 时间允许暂停或回跳，本地等待使用单调时间。支持 namespace、remap、图查询、日志、定时器、best effort / reliable 与 volatile / transient local，keep-last 深度 1..256。DDS 匹配数、等待超时和应用队列丢弃分别观察。

Rust Session 以 MessageIDL、ServiceIDL、ActionIDL 接受原生类型。Auto 公开切片为 Image、PointCloud2、Sample 的 delta/offset、Scale、AddTwoInts 与 Measure。异步入口返回整数事件，成功的值句柄再取 i64，失败返回负状态，读取前检查句柄。请求不自动重试，超时 -110 表示远端结果未知。Goal UUID 关联反馈和终态，取消确认不代表终态。原生 server 控制拒绝、取消及与成功竞争的结果，Auto Measure server 接受取消。官方完整样例另见专项路线。

## 资源、拒绝与计量

执行器只向本代次端点投递，Auto 通过 .wait 恢复。服务及动作请求使用独立队列，传感器队列按帧数与字节数淘汰或拒绝。最多 16 个 Auto 节点、每节点 256 个句柄和 256 个端点、64 个并发等待。关闭停止准入、排空帧、join 执行器，超时或仍有持有者报告 -16，可重试关闭。旧代次、错类型或失效访问返回 -12，已关闭返回 -1。显式停止和重建，不承诺透明热更。

按会话最多 64 MiB / 256 帧。直接持有 RMW sequence，实际切片只在同步调用内可用。Auto 的 ros_receive 使用 ACE EventView 传四字节小端 owner 描述符，取消、迟到和关闭描述符均由 ACE 调用归还。关闭描述符前可显式保留独立句柄。ros_row_sum 直接从 owner 同步借读，不导出借用票据。跨挂起只保留 owner 并重新借用。禁用保留时仅显式授权才物化一次，后续重用副本，仅借用时 -95。独占输出提交前的类型校验失败保留原值，交给传输后即使失败也消费，写入已转移缓冲区返回 -32。最后一次释放结清驻留。ros_stat 给出副本、驻留、释放、Sample 队列拒绝、帧错布局和超预算计数，ros_meter 统计 Rust 分配与批读调用。原生 C 分配、DDS 编码成本未知，Humble Fast DDS 不使用 loan。无设备、GUI 或生产实时保证。
