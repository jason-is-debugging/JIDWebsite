import type { DraftSiteConfig, PublicSiteConfig } from '@/types/siteConfig'

/**
 * mock 用的站点配置数据
 *
 * 形状与 backend-lead 的契约严格一致 —— api/ 层出口是 camelCase，
 * mock 也必须是 camelCase，切换 mock / 真实接口时组件不用改
 */

/** 关于页正文 —— 带代码块、表格与 mermaid，用来验证统一渲染组件 */
const ABOUT_MD = `## 你好

这是一个个人综合站点，包含**技术博客**、**文件分享**与**个人主页**三块。

### 代码示例

\`\`\`ts
interface Greeting {
  name: string
}

function greet(g: Greeting): string {
  return \`你好，\${g.name}\`
}
\`\`\`

### 架构图

\`\`\`mermaid
graph TD
  A[浏览器] --> B[Vue 3 前端]
  B --> C[Rust 后端]
  C --> D[(数据库)]
  C --> E[网盘存储]
\`\`\`

### 技术栈

| 层 | 选型 |
| --- | --- |
| 前端 | Vue 3 + TypeScript |
| 后端 | Rust + Axum |
| 数据库 | 外部独立服务 |

> 一句题外话：这里渲染的就是和博客详情完全一致的 Markdown 管线。
`

/** 已发布配置 */
export const mockPublicConfig: PublicSiteConfig = {
  version: 3,
  status: 'published',
  publishedAt: '2026-11-20T08:00:00Z',
  updatedAt: '2026-11-25T10:30:00Z',
  siteName: "JID's Space",
  logoUrl: null,
  avatarUrl: null,
  slogan: '写点代码，存点文件，顺便认识一下。',
  seoDescription: 'JID 的个人站点：技术博客、文件分享与个人主页。',
  footerCopyright: '© 2026 JID · Built with Vue 3 & Rust',
  icpNumber: null,
  aboutMd: ABOUT_MD,
  email: 'jid@example.com',
  socialLinks: [
    {
      id: 'sl_9f3a2c1b8d7e6f50',
      name: 'GitHub',
      kind: 'github',
      url: 'https://github.com/jid',
      icon: 'github',
      enabled: true,
      sortOrder: 1,
    },
    {
      id: 'sl_1c4b7e2f9a8d3056',
      name: 'Email',
      kind: 'email',
      url: 'mailto:jid@example.com',
      icon: 'message',
      enabled: true,
      sortOrder: 2,
    },
  ],
  home: {
    showBlog: true,
    showDrive: true,
    blogCount: 5,
    driveCount: 5,
  },
}

/** 草稿配置 */
export const mockDraftConfig: DraftSiteConfig = {
  version: 3,
  status: 'draft',
  source: 'published',
  publishedAt: '2026-11-20T08:00:00Z',
  updatedAt: '2026-11-25T10:30:00Z',
  hasUnpublishedChanges: false,
  siteName: mockPublicConfig.siteName,
  logoUrl: mockPublicConfig.logoUrl,
  avatarUrl: mockPublicConfig.avatarUrl,
  slogan: mockPublicConfig.slogan,
  seoDescription: mockPublicConfig.seoDescription,
  footerCopyright: mockPublicConfig.footerCopyright,
  icpNumber: mockPublicConfig.icpNumber,
  aboutMd: mockPublicConfig.aboutMd,
  email: mockPublicConfig.email,
  socialLinks: mockPublicConfig.socialLinks.map((link) => ({ ...link })),
  home: { ...mockPublicConfig.home },
}
