# three-repository-consumer

在 AutoLang、AutoMan、AutoUI 同组检出中验证管理规则、ACE AV 实际执行输出 42，以及协议请求的编码和解码。验收脚本检查五个关键包的唯一来源和实际路径，拒绝旧内核及 UI 实现进入消费方依赖树。

```text
python scripts/three-repository-fixture.py selftest
python scripts/three-repository-fixture.py run --phase ace --scratch <external-plan-directory> --require-complete
```

PLAN-832 的 pre-migration、source-switched 和 installed 阶段绑定当时的命令表、提交和安装收据，只供历史回放。当前 ace 阶段只证明外部消费，不出具安装收据。
