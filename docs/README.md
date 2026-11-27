# JID Website 文档索引

个人综合站点（博客 + 网盘 + 主页）的项目文档。

**存储形态**：博客数据存数据库（外部独立安装并以服务形式运行的数据库，具体产品 **TBD 待确认**），网盘内容存文件系统，两套分离且互不绑定。

## 目录结构

```
backend/          # Rust 后端代码
frontend/         # Vue 3 前端代码
storage/drive/    # 网盘数据目录
agent_outputs/    # 所有 agent 的文档类产出，按 agent 分文件夹
docs/             # 项目自身文档（本索引、团队说明）
```

**代码只放 `backend/` 和 `frontend/`。`agent_outputs/` 只放文档。**

## 本目录的文档

| 文档 | 说明 |
| --- | --- |
| [开发Agent团队.md](./开发Agent团队.md) | 8 个开发 agent 的职责、产出位置、协作流程、代码风格与安全共识、使用方式 |

## Agent 产出索引

各 agent 的产出在 `agent_outputs/` 下按 agent 分文件夹，文件名带阶段前缀。

| 目录 | 负责 agent | 内容 |
| --- | --- | --- |
| [`agent_outputs/project-manager/`](../agent_outputs/project-manager/) | 项目经理 | 需求文档、阶段任务拆解、验收标准 |
| [`agent_outputs/ui-designer/`](../agent_outputs/ui-designer/) | UI 设计师 | 设计基调、页面设计、可点击原型 |
| [`agent_outputs/backend-lead/`](../agent_outputs/backend-lead/) | 后端架构组长 | 接口契约、数据模型设计 |
| [`agent_outputs/frontend-lead/`](../agent_outputs/frontend-lead/) | 前端架构组长 | 前端模块设计 |
| [`agent_outputs/backend-dev/`](../agent_outputs/backend-dev/) | 后端主力开发 | 实现说明、变更记录 |
| [`agent_outputs/backend-test/`](../agent_outputs/backend-test/) | 后端测试开发 | 测试报告、缺陷报告 |
| [`agent_outputs/frontend-dev/`](../agent_outputs/frontend-dev/) | 前端主力开发 | 实现说明、变更记录 |
| [`agent_outputs/frontend-audit/`](../agent_outputs/frontend-audit/) | 前端审计员 | 审计报告 |

### 现有产出

| 文件 | 说明 |
| --- | --- |
| [需求文档.md](../agent_outputs/project-manager/需求文档.md) | 项目需求总览：站点定位、页面清单、各功能怎么用和要注意什么、权限总表、统一约定、待确认事项、阶段划分与验收标准 |
| [阶段规划总览.md](../agent_outputs/project-manager/阶段规划总览.md) | 四阶段划分、依赖关系、首次部署路径、跨阶段约定 |
| [阶段一-主页与后台框架.md](../agent_outputs/project-manager/阶段一-主页与后台框架.md) | 骨架、前台布局、Hero Bar、首页与关于页、首次初始化建管理员账号、后台框架、登录鉴权、站点配置、Markdown 渲染组件 v1 |
| [阶段二-云盘模块.md](../agent_outputs/project-manager/阶段二-云盘模块.md) | 节点模型、树形目录、文件 CRUD、权限继承规则、访客浏览与后台管理 |
| [阶段三-博客模块.md](../agent_outputs/project-manager/阶段三-博客模块.md) | 文章模型、分类与标签体系、文章 CRUD、编辑器、目录锚点、检索、可见性 |
| [阶段四-系统集成.md](../agent_outputs/project-manager/阶段四-系统集成.md) | 首页聚合、网盘作媒体库与引用保护、网盘交互补齐、本地 MD 推送、打磨运维 |

## 阶段速览

| 阶段 | 做什么 | 核心产出 |
| --- | --- | --- |
| 一 | 立骨架 + 站点门面 | Hero Bar、首页、关于页、首次初始化建管理员账号、后台能登录并改配置 |
| 二 | 云盘（最简版） | 树形目录 + 文件 CRUD + 权限管理 |
| 三 | 博客 | 文章 CRUD + 分类标签 + 编辑器 + 目录 + 检索 |
| 四 | 集成收尾 | 首页聚合、网盘作媒体库、预览搜索、MD 推送 |

## 快速导航

**需求文档**
- 站点定位与存储设计 → §一
- 页面清单 → §二
- 功能需求（怎么用 + 注意点） → §三
- 权限总表 → §四
- 统一约定 → §五
- 待确认事项 → §六
- 阶段划分与验收 → §七

**阶段文档**
- 阶段划分与依赖 → 阶段规划总览
- 阶段一 → 后端骨架 / 前台框架 / Hero Bar / 关于页 / **首次初始化** / 后台框架 / 登录鉴权 / 站点配置 / Markdown 渲染组件
- 阶段二 → 节点表设计 / 权限继承算法 / 访客树 / 后台管理 / 文件 IO 安全
- 阶段三 → 文章表 / 分类与标签体系 / 删除策略 / 编辑器 / 侧边目录 / 检索
- 阶段四 → 首页聚合 / 媒体引用机制 / 网盘搜索预览 / 本地 MD 推送 / 部署运维

**Agent 团队**
- 角色一览与协作流程 → 开发Agent团队
- agent 定义文件在 `.cursor/agents/` 下
- 项目规则在 `.cursor/rules/` 下

## 文档约定

- 需求文档面向"功能视角"，讲清功能怎么用、有哪些坑，不堆实现细节。
- 阶段文档面向"执行视角"，每条任务带完成标志，每阶段末尾有验收清单。
- 阶段文档中标为"本阶段不做"的内容，明确推到后续阶段或直接不做，不允许半吊子实现。
- 不包含：API 端点清单、数据库表完整字段定义、项目目录结构、具体技术库选型细节。
