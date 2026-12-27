import { beforeEach, describe, expect, it, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import type { App } from 'vue'
import DriveSearchBox from '@/components/common/DriveSearchBox.vue'
import { setupElementPlus } from '@/plugins/element-plus'
import type { DriveSearchHit, DriveSearchResponse } from '@/types/phaseFour'

function makeHit(id: number, name: string, path: string, parentId: number): DriveSearchHit {
  return { id, parentId, name, path, size: 128, mime: 'text/markdown', downloadCount: 0, updatedAt: '' }
}

function makeResponse(items: DriveSearchHit[], keyword = 'notes'): DriveSearchResponse<DriveSearchHit> {
  return { items, total: items.length, keyword }
}

function mountSearch(search: (q: string) => Promise<DriveSearchResponse<DriveSearchHit>>) {
  return mount(DriveSearchBox, {
    props: { search },
    global: {
      plugins: [{ install(app: App) { setupElementPlus(app) } }],
    },
  })
}

beforeEach(() => {
  vi.useFakeTimers()
})

describe('网盘搜索定位（N-01 / N-02）', () => {
  it('按文件名请求服务端并展示完整路径，点击结果抛出 locate', async () => {
    const hit = makeHit(42, 'notes.md', 'media/docs/notes.md', 9)
    const search = vi.fn().mockResolvedValue(makeResponse([hit]))
    const wrapper = mountSearch(search)
    await wrapper.find('input').setValue('notes')
    await vi.advanceTimersByTimeAsync(200)
    await flushPromises()

    expect(search).toHaveBeenCalledWith('notes')
    expect(wrapper.text()).toContain('/media/docs/notes.md')
    const item = wrapper.find('.drive-search__item')
    await item.trigger('mousedown')
    expect(wrapper.emitted('locate')).toEqual([[hit]])
  })

  it('快速输入丢弃过期响应，只保留最后一次结果', async () => {
    let resolveFirst: ((res: DriveSearchResponse<DriveSearchHit>) => void) | undefined
    const search = vi
      .fn()
      .mockImplementationOnce(
        () =>
          new Promise<DriveSearchResponse<DriveSearchHit>>((resolve) => {
            resolveFirst = resolve
          }),
      )
      .mockResolvedValueOnce(makeResponse([makeHit(2, 'second.md', 'second.md', 1)], 'second'))
    const wrapper = mountSearch(search)

    await wrapper.find('input').setValue('a')
    await vi.advanceTimersByTimeAsync(200)
    await wrapper.find('input').setValue('second')
    await vi.advanceTimersByTimeAsync(200)
    resolveFirst?.(makeResponse([makeHit(1, 'first.md', 'first.md', 1)], 'a'))
    await flushPromises()

    expect(wrapper.text()).toContain('second.md')
    expect(wrapper.text()).not.toContain('first.md')
  })

  it('搜索失败不抛未捕获异常，展示友好提示', async () => {
    const search = vi.fn().mockRejectedValue(new Error('boom'))
    const wrapper = mountSearch(search)
    await wrapper.find('input').setValue('x')
    await vi.advanceTimersByTimeAsync(200)
    await flushPromises()

    expect(wrapper.text()).toContain('搜索失败')
    expect(wrapper.emitted('error')).toBeTruthy()
  })
})
