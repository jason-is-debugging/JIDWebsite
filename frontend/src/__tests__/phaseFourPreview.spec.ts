import { beforeEach, describe, expect, it, vi } from 'vitest'
import { mount, flushPromises } from '@vue/test-utils'
import type { App } from 'vue'
import DrivePreviewModal from '@/components/front/DrivePreviewModal.vue'
import { setupElementPlus } from '@/plugins/element-plus'
import type { PublicDriveNode } from '@/types/drive'
import type { PreviewDetail } from '@/api/phaseFour'

const node = (id: number, name: string, mime: string): PublicDriveNode => ({
  id,
  parentId: 1,
  name,
  kind: 'file',
  size: 128,
  mime,
  createdAt: '2026-01-01T00:00:00Z',
  updatedAt: '2026-01-01T00:00:00Z',
})

function mountPreview(
  current: PublicDriveNode,
  siblings: PublicDriveNode[],
  previewApi: (id: number) => Promise<PreviewDetail>,
) {
  return mount(DrivePreviewModal, {
    props: { modelValue: current, siblings, previewApi },
    global: {
      plugins: [{ install(app: App) { setupElementPlus(app) } }],
    },
  })
}

beforeEach(() => {
  vi.stubGlobal('fetch', vi.fn().mockResolvedValue({ ok: true, text: async () => '# 预览正文' }))
})

describe('统一文件预览弹窗（N-03..N-06）', () => {
  it('图片预览支持缩放与旋转，ESC 关闭', async () => {
    const img = node(1, 'photo.png', 'image/png')
    const wrapper = mountPreview(img, [img, node(2, 'next.png', 'image/png')], vi.fn())
    expect(wrapper.find('img.drive-preview__image').exists()).toBe(true)
    const zoomIn = wrapper.findAll('button').find((b) => b.attributes('aria-label') === '放大')
    const rotate = wrapper.findAll('button').find((b) => b.attributes('aria-label') === '旋转')
    await zoomIn!.trigger('click')
    expect(wrapper.text()).toContain('125%')
    await rotate!.trigger('click')
    expect(wrapper.find('img').attributes('style')).toContain('rotate(90deg)')

    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))
    expect(wrapper.emitted('update:modelValue')).toEqual([[null]])
  })

  it('Markdown 预览通过统一 MarkdownView 渲染正文', async () => {
    const md = node(3, 'note.md', 'text/markdown')
    const detail: PreviewDetail = {
      id: 3,
      parentId: 1,
      name: 'note.md',
      kind: 'file',
      path: 'note.md',
      size: 128,
      mime: 'text/markdown',
      permission: 'public',
      effectivePermission: 'public',
      permissionSource: 'self',
      permissionSourceNodeId: 3,
      permissionSourceNodeName: 'note.md',
      permissionSourcePath: 'note.md',
      blockedByNodeId: null,
      blockedByNodeName: null,
      blockedByNodePath: null,
      sortOrder: 0,
      createdAt: '',
      updatedAt: '',
      ancestors: [],
      downloadUrl: '/api/drive/files/3/download',
      contentUrl: '/api/drive/files/3/content',
    }
    const wrapper = mountPreview(md, [md], vi.fn().mockResolvedValue(detail))
    await flushPromises()
    expect(wrapper.find('.markdown-view').exists() || wrapper.text().includes('预览正文')).toBe(true)
  })

  it('音视频使用原生播放器；目录内左右切换', async () => {
    const first = node(4, 'clip.mp4', 'video/mp4')
    const second = node(5, 'song.mp3', 'audio/mpeg')
    const wrapper = mountPreview(first, [first, second], vi.fn())
    expect(wrapper.find('video[controls]').exists()).toBe(true)
    const next = wrapper.findAll('button').find((b) => b.attributes('aria-label') === '下一个文件')
    await next!.trigger('click')
    await wrapper.setProps({ modelValue: second })
    expect(wrapper.find('audio[controls]').exists()).toBe(true)
  })

  it('不支持的类型与加载失败都有友好提示', async () => {
    const bin = node(6, 'archive.zip', 'application/zip')
    const wrapper = mountPreview(bin, [bin], vi.fn())
    expect(wrapper.text()).toContain('暂不支持在线预览')
    await wrapper.setProps({ modelValue: node(7, 'broken.png', 'image/png') })
    await wrapper.find('img').trigger('error')
    expect(wrapper.text()).toContain('图片加载失败或无权访问')
  })
})
