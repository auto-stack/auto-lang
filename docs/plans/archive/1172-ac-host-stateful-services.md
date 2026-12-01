
## 附录：PLAN-1074 W3 转出接收（2026-12-01 用户裁定）

PLAN-1074 `UI-W3-A2R` 以 **80 通 ＋ 2 转出**签收；下列两页自 W3 分母转出到本计划（AC-HOST B 层）线，原 W3 证据不充 PASS：

| 页 | 首错 | 需要的 B 层面 |
|---|---|---|
| `012-clock` | `auto.widget.storage.get.v1` 在 A2R compute surface 外 | A2R/宿主的 storage get/set 桥接与作用域 |
| `013-todo` | `ace.desktop.todo-binding: host has not granted the local Todo service` | 本地 Todo 服务授权（ASE M0 ServiceBinding）接入产品窗口/包桥 |

两页的 A2R 模块已能构建（012 走 collections lane；013 的 state cell 已由模块 static 派生），卡在宿主服务。接收方须按 W1/W2 原行在原产品入口真窗复验（帧、交互、错误、资源），完成后回补 W3 台账；本计划已归档，实际执行由后续 host-service 计划承接。债务登记见 `KNOWN-DEBT-AND-RISKS.md` D-1074-03。
