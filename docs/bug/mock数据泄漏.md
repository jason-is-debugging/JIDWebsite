# 生产环境 Mock 数据泄漏 Bug

> 发现时间：2026-11-27（首次部署到生产后浏览器实测）
> 影响范围：**整个站点的前端内容全是假数据**

## 现象

部署到 `8.134.215.23` 后，浏览器打开首页显示的是 mock 数据，而不是服务器上的真实数据：

| 位置 | 页面显示（mock） | 服务器真实值 |
| --- | --- | --- |
| 站点名 | `JID's Space` | `JID 空间` |
| 标语 | 写点代码，存点文件，顺便认识一下。 | 低配也能跑 |
| 关于页 | 完整的技术栈表格、代码示例、架构图 | `# 关于\n\n测试 **Markdown**` |
| 初始化提示条 | 显示「站点尚未初始化，点击前往设置管理员账号」 | `initialized: true` |
| 登录页用户名预填 | 空 | `admin` |
| 点击「登录」 | 被弹到 `/admin/setup` 初始化页 | 正常进入后台 |

**关键混淆点**：后端 API 完全正常 —— `/api/setup/status` 返回 `{"initialized":true,"web_setup_available":false,"admin_username":"admin"}`，`/api/site-config` 返回正确的配置。但前端**根本没调这些接口**，全部走了 mock 分支。

## 根因

`frontend/.env`（**提交进了 git**）：

```ini
VITE_USE_MOCK=true
```

`frontend/src/mocks/index.ts:10`：

```ts
export const USE_MOCK = import.meta.env.VITE_USE_MOCK === 'true'
```

Vite 在**构建时**静态替换 `import.meta.env.*`。`pnpm run build` 用 production mode，加载 `.env`（`.env.production` 不存在），于是 `VITE_USE_MOCK=true` 被**硬编码进生产 bundle**。

`frontend/.env.local` 存在，但内容全是注释（只是举例说明怎么关 mock），没实际生效。

结果：`src/api/*.ts` 里所有 `if (USE_MOCK) return mockXXX()` 分支在生产环境全部生效。

## 为什么这是个严重 bug

1. **数据不一致** —— 前端展示的和数据库里的完全是两回事，管理员在后台改配置前台也不变
2. **路由逻辑错乱** —— 初始化状态错误导致路由守卫把已初始化站点当成未初始化，管理员**无法登录后台**
3. **内容严重过期** —— mock 里的「数据库：外部独立服务」在 SQLite 决策后就已经是错的
4. **有欺骗性** —— 页面看起来完全正常，只有对着后端数据比对才能发现

## 修复方案

用**编译期常量** `import.meta.env.DEV` 来 gate 住，而不只是 `import.meta.env.VITE_USE_MOCK`：

```ts
// 生产构建时 import.meta.env.DEV 被静态替换成 false
// 即使 VITE_USE_MOCK 被误设成 true 也无效
export const USE_MOCK = import.meta.env.DEV && import.meta.env.VITE_USE_MOCK === 'true'
```

- `.env` 里 `VITE_USE_MOCK` 默认改 `false`
- mock 只用于开发期后端未就绪时独立预览
- 生产构建恒定走真实后端

## 验证方法

```bash
cd frontend
pnpm run build
# bundle 里不应再有 mock 数据特征字符串
grep -rl "JID's Space" dist/assets/ && echo "❌ mock 残留" || echo "✅ 无 mock 残留"
```

浏览器侧验证：打开首页，站点名应与 `/api/site-config` 返回的 `site_name` 一致；`/admin/login` 页面点登录应进后台而非被弹到初始化页。

## 教训

**`.env` 里放会进生产 bundle 的开关是危险做法。** Vite 的 `import.meta.env` 没有 dev/prod 隔离语义 —— `.env` 对所有 mode 生效。想让某个行为只在开发期存在，必须用 `import.meta.env.DEV` 这种构建期常量做双重保险，不能只靠环境变量值。

同理，`.env`（提交进仓库的默认配置）里的任何值都会进生产包。需要「生产必然关闭」的行为，代码里必须有编译期兜底。
