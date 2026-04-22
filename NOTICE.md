# Notice

## 上游来源

本仓库 `pretext-rs` 来源于原项目 `pretext`。

- 项目名：`pretext`
- 仓库地址：`https://github.com/chenglou/pretext`
- npm 包：`@chenglou/pretext`
- 上游许可证：MIT

上游仓库的 `README`、代码结构、公开接口、测试样本与行为约束，是本项目 Rust 迁移工作的主要参考来源。

## 当前仓库的性质

`pretext-rs` 不是上游官方维护的 Rust 版本。  
它是一个基于上游项目进行 API/行为迁移的 Rust 实现，并由 AI 辅助生成、改写、补测试、做 JS/Rust 对比验证。

更准确地说：

- 行为目标：尽量对齐上游 `pretext`
- 实现语言：Rust
- 当前仓库定位：AI 辅助生成与人工/自动化迭代的迁移版

## 版权与许可证说明

- 原项目的版权与许可证归属于原 `pretext` 项目及其贡献者
- 本仓库保留对上游来源的明确署名与引用
- 使用、分发和修改时，应同时遵守本仓库和上游项目所采用的 MIT 许可证要求

## 能力与来源边界

本仓库当前已经迁移：

- 核心文本分析与断行逻辑
- rich-inline
- 一部分共享工具与 CLI
- Rust 测试与 JS/Rust 行为对比链路

本仓库当前未完全迁移：

- 浏览器页面
- 浏览器 demo
- 强依赖浏览器自动化与 DOM 测量的工具链

详见：

- [docs/PROJECT.md](./docs/PROJECT.md)
- [docs/API.md](./docs/API.md)
- [PORT_AUDIT.md](./PORT_AUDIT.md)
