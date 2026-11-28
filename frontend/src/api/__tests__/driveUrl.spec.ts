import { describe, it, expect } from 'vitest'
import { resolveApiPath } from '@/api/drive'

/**
 * 锁定一个真实踩过的坑。
 *
 * 后端返回的 download_url / content_url **已含 `/api` 前缀**
 * （形如 `/api/drive/files/12/download`）。
 *
 * 如果前端再拼一次 baseURL（同源部署时 baseURL = '/api'），
 * 就会变成 `/api/api/drive/files/12/download` → 404。
 *
 * 阶段一的 logoUrl 是同样的形态，处理方式一致：
 * 站内相对路径**原样使用**，不做任何拼接
 * （见 `FrontNav.vue` 直接把它当 `<img :src>` 用）。
 */
describe('resolveApiPath —— 站内路径不重复拼 /api', () => {
  it('站内绝对路径原样返回，不重复拼 /api', () => {
    expect(resolveApiPath('/api/drive/files/12/download')).toBe(
      '/api/drive/files/12/download',
    )
  })

  it('不含 /api 前缀的站内路径也不拼', () => {
    expect(resolveApiPath('/site-assets/logo.png')).toBe('/site-assets/logo.png')
  })

  it('已经是完整 URL 的原样返回', () => {
    const url = 'https://cdn.example.com/a.png'
    expect(resolveApiPath(url)).toBe(url)
  })

  it('不含前导斜杠的相对路径才补斜杠', () => {
    expect(resolveApiPath('a/b.png')).toBe('/api/a/b.png')
  })
})
