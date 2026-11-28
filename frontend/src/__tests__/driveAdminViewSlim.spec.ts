import { describe, it, expect } from 'vitest'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'

/**
 * `DriveAdminView.vue` 瘦身 —— 页面不再自己管对话框
 *
 * ## 为什么测这个
 *
 * 页面文件曾经 666 行，超出项目约定的 300 行上限（vue-frontend.mdc：
 * 「组件单一职责，几十到两百行。超过 300 行说明该拆了」）。
 *
 * ⚠️ **这类「结构约束」很难靠行为测试兜住** ——
 *    搬移以后功能都正常，但页面又慢慢长回去，没人会发现。
 *    所以这里直接把结构钉住。
 *
 * ## 拆到了哪
 *
 * | 抽出的东西 | 位置 |
 * | --- | --- |
 * | 五个对话框的开关状态与提交逻辑 | `composables/useDriveAdminDialogs.ts` |
 * | 数据加载（列表 / 目录详情 / 节点详情 / 刷新） | `composables/useDriveAdminData.ts` |
 */

const SRC = join(process.cwd(), 'src')

const pagePath = join(SRC, 'views/admin/DriveAdminView.vue')
const page = readFileSync(pagePath, 'utf-8')

/** 页面里 `<script setup>` 段的行数 */
function scriptLines(content: string): number {
  const start = content.indexOf('<script setup lang="ts">')
  const end = content.indexOf('</script>', start)
  return content.slice(start, end).split('\n').length
}

describe('DriveAdminView.vue —— 页面瘦身', () => {
  it('页面文件总行数在 500 行以内（搬移前是 666 行）', () => {
    const total = page.split('\n').length
    expect(total).toBeLessThanOrEqual(500)
  })

  it('脚本段在 300 行以内（项目约定的组件上限）', () => {
    expect(scriptLines(page)).toBeLessThanOrEqual(300)
  })

  it('页面用的是 useDriveAdminDialogs 组合式函数', () => {
    expect(page).toContain('useDriveAdminDialogs')
    expect(page).toContain("from '@/composables/useDriveAdminDialogs'")
  })

  it('页面不再自己声明对话框的 visible / target / submitting 状态', () => {
    // ⚠️ 搬移前页面里有这些声明
    const dialogStateInPage = [
      /const\s+nameVisible\s*=\s*ref\(/,
      /const\s+uploadVisible\s*=\s*ref\(/,
      /const\s+deleteVisible\s*=\s*ref\(/,
      /const\s+batchVisible\s*=\s*ref\(/,
      /const\s+moveVisible\s*=\s*ref\(/,
      /const\s+moveTarget\s*=\s*ref\(/,
      /const\s+deleteTarget\s*=\s*ref\(/,
      /const\s+nameTarget\s*=\s*ref\(/,
    ].filter((re) => re.test(page))

    expect(dialogStateInPage).toEqual([])
  })

  it('页面不再自己实现对话框的提交逻辑', () => {
    // ⚠️ 搬移前页面里自己写了这些函数
    const handlersInPage = [
      /function\s+handleNameSubmit\s*\(/,
      /function\s+handleDeleteConfirm\s*\(/,
      /function\s+handleMoveSubmit\s*\(/,
      /function\s+handleBatchSubmit\s*\(/,
      /function\s+openCreateDialog\s*\(/,
      /function\s+openDeleteDialog\s*\(/,
    ].filter((re) => re.test(page))

    expect(handlersInPage).toEqual([])
  })

  it('模板与布局仍留在页面里（没有把页面整个搬走）', () => {
    expect(page).toContain('<template>')
    expect(page).toContain('drive-admin-view__body')
    expect(page).toContain('<DriveAdminTable')
    expect(page).toContain('<PermissionPanel')
    expect(page).toContain('<DriveMoveDialog')
  })

  it('样式仍然走外部 CSS 文件（没有把 CSS 塞回页面）', () => {
    expect(page).toContain('<style scoped src="./driveAdminView.css"></style>')
  })
})

describe('抽出的两个组合式函数', () => {
  it('useDriveAdminDialogs 存在且导出五个对话框的状态', () => {
    const content = readFileSync(join(SRC, 'composables/useDriveAdminDialogs.ts'), 'utf-8')
    expect(content).toContain('export function useDriveAdminDialogs')
    for (const name of [
      'nameVisible',
      'uploadVisible',
      'deleteVisible',
      'batchVisible',
      'moveVisible',
    ]) {
      expect(content).toContain(name)
    }
  })

  it('useDriveAdminData 存在且导出数据加载函数', () => {
    const content = readFileSync(join(SRC, 'composables/useDriveAdminData.ts'), 'utf-8')
    expect(content).toContain('export function useDriveAdminData')
    for (const name of [
      'loadChildren',
      'loadCurrentDir',
      'loadDetail',
      'refreshAfterMutation',
    ]) {
      expect(content).toContain(name)
    }
  })

  it('两个组合式函数各自在 300 行以内', () => {
    for (const file of [
      'composables/useDriveAdminDialogs.ts',
      'composables/useDriveAdminData.ts',
    ]) {
      const content = readFileSync(join(SRC, file), 'utf-8')
      expect(content.split('\n').length).toBeLessThanOrEqual(300)
    }
  })
})
