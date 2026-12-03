# AutoScape 独立应用与上游边界

> 来源：[PLAN-1138](../../plans/archive/1138-autoscape-independent-app-migration.md)。应用仓为 [auto-stack/auto-scape](https://github.com/auto-stack/auto-scape)，从经审版本的 [依赖装配脚本](https://github.com/auto-stack/auto-scape/blob/aa33dea2c98eb896e021aa509c2c92587cdb9368/scripts/setup-upstreams.ps1)取得锁定依赖。

## 应用和共享引擎

- AutoScape 是独立 Windows 浏览器产品，应用仓负责启动二进制、七区宿主窗口、地址栏、页签、历史、收藏以及 Gallery 界面。应用使用 AutoLang 的 ACE/ASE 运行时，使用 AutoUI 的 AGE 原生视图、输入和会话宿主接口。AutoUI 的选中包视图与代次约束的焦点请求可由应用直接消费。
- Counter 和 Clock 使用 AutoLang 的 ASE 固定样本。Todo 使用 AutoUI 原 013 工程及 Gallery 来源核验。只读网络借助 AutoWeb、ASE 导航策略、AutoUI TLS 客户端及 AutoDown 原生文档。应用和共享仓之间无反向 Cargo 依赖。
- 从新仓的 `upstreams.json` 解析四个同级源码检出。从 GitHub 新检出后运行应用仓的 `scripts/setup-upstreams.ps1`，再执行 `cargo build --locked`。安装脚本校验精确 Git 对象和原 Todo 字节。Windows 检出路径较长时为这次 Git 操作启用 `core.longpaths`。应用锁解析到该组路径，继承共享 Iced 补丁。Windows 从另一当前目录可启动该源构建。安装包及系统默认入口另有交付条件。

## 通过验收的应用行为

- 默认打开 `app://auto.gallery/`，登记 Counter、Clock、Todo。索引与教程/源码只读预览无需加载演示应用。Todo 首次打开走原应用的延迟闭包准备和原生包视图。
- 收藏保存在浏览器配置根。Todo 默认内存运行，显式既存绝对数据根开启耐久化。变更项和收藏经两个进程重启验证，第二次进程读回快照时保持字节一致。
- `https://` 与 `autoweb://` 继续消费既有 HTTPS 只读导航合同。Windows 新窗口从真实测试 TLS 站打开 AutoDown 页，证书信任局限于被测客户端；协议、缓存、取消与拒绝用例随新应用重放。

既有原型入口在交接期间继续由 AutoUI 持有。全量目录、依赖 1099 的混合示例、内容发行以及 AutoOS 默认入口另有计划。
