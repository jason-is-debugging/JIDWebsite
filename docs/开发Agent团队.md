# 开发 Agent 团队

本项目的 agent 团队定义在 `.cursor/agents/` 下，共 8 个角色。

## 角色一览

| Agent | 定义文件 | 职责 | 产出位置 | 产出内容 |
| --- | --- | --- | --- | --- |
| 项目经理 | `.cursor/agents/project-manager.md` | 把粗略想法细化成完整需求规格 | `agent_outputs/project-manager/` | 需求文档（功能 / 坑位 / 权限 / 边界 / 验收） |
| UI 设计师 | `.cursor/agents/ui-designer.md` | 设计界面与全局视觉基调 | `agent_outputs/ui-designer/` | 设计基调 + 分页面设计文档 + 可点击原型 |
| 后端架构组长 | `.cursor/agents/backend-lead.md` | 设计 API 契约、数据模型、分层约定 | `agent_outputs/backend-lead/` | 接口设计文档 |
| 前端架构组长 | `.cursor/agents/frontend-lead.md` | 设计前端模块划分、组件层级、路由与类型 | `agent_outputs/frontend-lead/` | 前端模块设计文档 |
| 后端主力开发 | `.cursor/agents/backend-dev.md` | 实现 Rust 后端功能 | 代码进 `backend/`，说明进 `agent_outputs/backend-dev/` | 实现代码 + 单元测试 + 实现说明 |
| 后端测试开发 | `.cursor/agents/backend-test.md` | 补齐后端测试、暴露实现缺陷 | 测试进 `backend/`，报告进 `agent_outputs/backend-test/` | 单元 / 集成 / 权限测试 + 缺陷报告 |
| 前端主力开发 | `.cursor/agents/frontend-dev.md` | 实现 Vue 3 前端功能 | 代码进 `frontend/`，说明进 `agent_outputs/frontend-dev/` | 实现代码 + 实现说明 |
| 前端审计员 | `.cursor/agents/frontend-audit.md` | 审查前端实现与基准的一致性 | `agent_outputs/frontend-audit/` | 审计报告 |

## 产出目录约定

```
agent_outputs/             # 所有 agent 的文档类产出
├── project-manager/       # 需求文档、阶段任务拆解
├── ui-designer/           # 设计基调、页面设计
│   └── prototype/         # 可点击 HTML 原型
├── backend-lead/          # 接口契约、数据模型设计
├── frontend-lead/         # 前端模块设计
├── backend-dev/           # 实现说明、变更记录
├── backend-test/          # 测试报告、缺陷报告
├── frontend-dev/          # 实现说明、变更记录
└── frontend-audit/        # 审计报告

backend/                   # Rust 代码
frontend/                  # Vue 3 代码
docs/                      # 项目自身文档（索引、本团队说明）
```

**核心规则**：

- **`agent_outputs/` 只放文档类产出**（Markdown、HTML 原型、报告）。**代码一律进 `backend/` 与 `frontend/`。**
- 每个 agent **只写自己的子目录**，不写别人的，也不写 `docs/`。
- 文件名带阶段前缀，便于按阶段归档：`阶段二-接口设计.md`、`阶段二-测试报告.md`。
- 下一个环节的 agent **只认 `agent_outputs/` 里的上一环产出作为输入**，不认口头约定。

## 各阶段的协作流程

```
阶段开始
   │
   ├──► 项目经理：细化本阶段需求
   │      输出到 agent_outputs/project-manager/
   │
   ├──► UI 设计师：先定/沿用设计基调，再设计本阶段界面
   │      输出到 agent_outputs/ui-designer/
   │      ★ 人工评审通过后才能继续 ★
   │
   ├──► 后端架构组长：设计 API 契约与数据模型
   │      输出到 agent_outputs/backend-lead/
   │
   ├──► 前端架构组长：设计前端模块划分与类型
   │      输出到 agent_outputs/frontend-lead/
   │      （对照后端契约，缺字段当场提出）
   │
   ├──► 后端主力开发 ──► 后端测试开发
   │      代码→backend/      测试→backend/
   │      说明→agent_outputs/backend-dev/
   │                         报告→agent_outputs/backend-test/
   │      ★ 代码与测试必须对得上 ★
   │
   └──► 前端主力开发 ──► 前端审计员
          代码→frontend/       报告→agent_outputs/frontend-audit/
          说明→agent_outputs/frontend-dev/
          ★ 审计问题回给主力开发改 ★
```

## 关键约束

### 人工卡点

- **UI 设计必须经人工评审通过**，之后才能进入开发。这是唯一强制的人工卡点。
- 其他环节的 agent 之间可以自主协作。

### 顺序不可颠倒

1. **需求 → 设计 → 实现**。没设计就实现，等于返工。
2. **契约先于实现**。后端契约和前端模块设计先定，两边再并行开工。
3. **审计在实现之后**，不替代实现。

### 分工边界

| 角色 | 只做 | 不做 |
| --- | --- | --- |
| 项目经理 | 写需求 | 不写代码，不定 API |
| UI 设计师 | 出视觉与交互设计 | 不写业务代码，不定数据模型 |
| 架构组长 | 定契约与结构 | 不写实现代码 |
| 主力开发 | 写实现 | 不改契约（要改先提出来） |
| 测试开发 | 写测试、报 bug | **不改实现代码** |
| 审计员 | 审查、提问题 | **不改代码** |

### 代码风格共识（所有开发角色共享）

- **小而精的模块化**：每个文件职责清晰、大小适中，不过度抽象，不用复杂语言特性。
- **TypeScript / Vue 3 / Rust 的常规特性**就够，不需要宏、类型体操、自研框架。
- **设计模式用到才用**，只在该用的地方用，判断标准是"是否让代码更好懂"。
- **前端测试可以先写得轻**，但**后端测试必须丰富**：单元测试覆盖全部分支与边界，集成测试覆盖每个接口的正常与错误路径，权限测试覆盖每个敏感接口。

### 关键安全约定（所有角色共享）

- **权限校验集中在后端 service 层**，前端守卫只是第一道门。
- **不可见资源按"不存在"处理**，私有内容对游客返回 404 语义，不返回 403。
- **管理员只有一个**，首次初始化时创建且只能建一次。

## 使用方式

在 Cursor 中直接点名调用，例如：

```
用 project-manager 细化一下网盘模块的权限设计
用 ui-designer 为阶段二设计网盘页面
用 backend-lead 设计阶段二的网盘接口
用 backend-dev 实现网盘的树查询接口
用 backend-test 给网盘权限逻辑补测试
用 frontend-dev 实现网盘的目录树组件
用 frontend-audit 审查网盘前端实现
```

`description` 字段里写了触发条件，正常情况下 Cursor 会自动委派。
