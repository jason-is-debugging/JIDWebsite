# 空态判定失效：`pruned` 分支是死代码

> 状态：**待修复**。协调者实测结论。
>
> 复现环境：后端 `127.0.0.1:3111` + 前端 Vite `localhost:5199`。
> 管理员 `admin` / `JidSite2026`，token 在 `/tmp/jidtest/token`。

---

## 现象

访客访问 `/drive?dir=7`（`vault` 是 public 目录，唯一子目录 `hidden` 是 private）：

页面显示：

> **此目录为空**
> 里面暂时没有可下载的文件。

但事实是**目录里有内容，只是不公开**。UI 设计 §3.5 要求显示：

> 此目录下没有可公开的内容
> 里面的内容没有对外开放。

⚠️ 措辞错误的另一面：显示「此目录为空」等于告诉访客
「这个目录确实存在且是空的」——而事实是它有内容。
显示「没有可公开的内容」只暗示有内容，不说有几个、不说什么内容。

---

## 根因：`pruned` 分支永远走不到

`frontend/src/views/front/DriveView.vue` 的判定：

```ts
const emptyKind = computed<'root' | 'dir' | 'pruned'>(() => {
  if (items.value.length > 0) return 'dir'
  if (currentDirId.value === ROOT_ID) return 'root'
  const treeCount = treeChildCount.value
  if (treeCount !== null && treeCount > 0) return 'pruned'   // ← 永远不成立
  return 'dir'
})

async function loadTreeChildCount(dirId: number): Promise<void> {
  const res = await getPublicTree(dirId)
  treeChildCount.value = res.items.length
}
```

判定思路是「用树接口的子节点数对比内容列表长度」——
UI 设计 §570 的**方案 A**。

⚠️ **但方案 A 在访客侧不可行**：
树接口 `GET /drive/tree?parent_id=X` 与内容列表 `GET /drive/nodes/X/children`
**走的是同一个剪枝函数**，返回长度恒等。

### 实测铁证

```
目录 1 → 树接口 items: 3 | 内容列表 items: 3  → 差值: 0
目录 2 → 树接口 items: 1 | 内容列表 items: 1  → 差值: 0
目录 7 → 树接口 items: 0 | 内容列表 items: 0  → 差值: 0
```

目录 7 就是 `vault` —— 它确实有一个 private 子目录，
但**两个接口都把它剪掉了**，都是 0。

后端代码印证：

- `backend/src/services/drive/guest.rs:16` — `guest_tree` 调 `list_visible_children`
- `backend/src/services/drive/guest.rs:39` — `guest_children` 也调 `list_visible_children`

同一个函数、同一个剪枝口径 → 长度恒等 → `treeCount > 0` **永不成立** →
`pruned` 是**死代码** → 永远显示「此目录为空」。

### 这不是「深链退化」，是访客侧的根本限制

UI 设计 §570 自己也标注了这个前提：

> 方案 A 有个前提：树与内容列表都加载了同一个目录。
> 若用户是深链直接进来的，树上没有该节点 → 退化为显示「这个目录是空的」（可接受）。
> **留作待确认项 P4。**

实际情况比这更糟 —— 不是「深链退化」，而是**访客侧永远无法区分**这两种情况。

---

## 需要的改动（契约层面）

区分这两种情况需要知道「这个目录**实际**有没有子节点」，
而访客侧拿到的是剪枝后的结果。要区分，必须让后端多给一个字段。

后端**已有** `has_visible_children`（`backend/src/repositories/sqlx/drive/flags.rs:30`），
但访客侧的 `guest_tree` / `guest_children` **没有把它放进响应**。

⚠️ 第一步是确认 `flags.rs` 里 `has_visible_children` 与 `visible_children_flags` 的确切语义：

- 若是「**实际**有子节点」（不考虑权限）→ 直接可用
- 若是「有**可见**子节点」→ 对区分空态没用，需要另加「实际子节点数」的字段

请：

1. 确认 `flags.rs` 里两个函数的语义
2. 语义合适就在访客侧响应里加上该字段
3. 前端 `emptyKind` 改用这个字段判定 `pruned`
4. ⚠️ **该字段不能泄露私有节点的存在细节** ——
   「这个目录没有公开内容」只暗示有内容，不说有几个、不说什么内容。
   如果后端给出「有 3 个私有子节点」这种信息，就是隐私泄露了。
   一个布尔值（「实际有子节点」）是安全的。

---

## 若不想改契约

退而求其次：让访客侧的**树接口不剪枝**（只对当前可见目录展开），
靠 `has_children`（该节点自己的真实子节点数）判定。
但这会让访客侧看到私有目录的**存在**（虽然看不到内容），
违反「不可见资源按不存在处理」的项目基线 —— **不推荐**。

---

## ⚠️ 顺带纠正实现说明里的一个错误结论

`agent_outputs/frontend-dev/阶段二-云盘前端实现.md` 的 **C-3** 条写着：

> 后端实现说明 §P4 明确：后端不额外区分「空目录」与「子节点全私有」，
> 但**两个接口在同一目录上的 items 长度可以直接比**（同一剪枝口径）。
> 树接口看到 3 个、内容列表看到 0 个 → 那 3 个被剪掉了。

**「同一剪枝口径」恰恰意味着长度恒等，不是「可以直接比」。**
这个推理方向反了 —— 实测差值恒为 0。

实施说明里的 C-3 需要一并更正，否则它会把这个错误结论固化下来。

---

## 测试数据

```
vault/             ← public 目录（id=7）
└── hidden/        ← private 子目录（id=8），用于复现

media/             ← public（id=2）
├── images/        ← public（id=3）
│   └── test.txt   ← public 文件
└── secrets/       ← private（id=4），访客剪掉
    └── hidden/    ← 自身 public 但被祖先 private 阻断（组合 5，id=5）
```

⚠️ 后端有个已知 bug（`ensure_ready` 没被调用，存储目录不自建），
**已由另一个 agent 修复并提交**（`5034e78`）。
重新建库的话记得先 `mkdir -p <STORAGE_DIR>/drive`。

## 验证

- 访客访问 `/drive?dir=7` → 显示「此目录下没有可公开的内容」而非「此目录为空」
- 访客访问一个**真的空**的 public 目录 → 显示「此目录为空」
- 访客访问根目录（无任何公开内容）→ 显示「这里还没有公开文件」
