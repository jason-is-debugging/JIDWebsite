/**
 * 搜索命中高亮
 *
 * ⚠️ **必须转义后再拼 `<mark>`** —— 后端返回的是**原始纯文本**，
 *    没有 `<mark>` 标签。直接拼字符串就是 XSS —— 搜索词塞 `<script>` 就会执行。
 *
 * ⚠️ **只转义 HTML 特殊字符，不转义 Markdown** ——
 *    摘要里本来就可能有 `*` `_` 等 Markdown 记号，但摘要是纯文本不是 Markdown，
 *    转义 Markdown 会让摘要显示成乱码。
 */

/** HTML 特殊字符转义 */
function escapeHtml(text: string): string {
  return text
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;')
}

/** 正则元字符转义 —— 关键词里可能有 `.` `*` `+` 等 */
function escapeRegExp(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
}

/**
 * 高亮命中的关键词
 *
 * @param text 原始文本（后端返回的纯文本）
 * @param keyword 搜索关键词。**空字符串时原样返回**（转义后）
 *
 * ⚠️ **多个关键词用空格分隔 → AND 关系** —— 所以每个词都要高亮，
 *    不是「任意一个命中」。
 *
 * @returns 已转义、命中处包了 `<mark>` 的 HTML 字符串
 */
export function highlightText(text: string, keyword: string): string {
  const escaped = escapeHtml(text)
  const keywords = keyword
    .split(/\s+/)
    .map((k) => k.trim())
    .filter((k) => k !== '')

  if (keywords.length === 0) return escaped

  // ⚠️ **先转义关键词，再拼正则** —— 否则关键词里的正则元字符会被当语法。
  //    转义后的关键词里含 `&amp;` 等实体，正则里要当作普通字符。
  const pattern = keywords.map((k) => escapeRegExp(escapeHtml(k))).join('|')

  // ⚠️ **全局 + 不区分大小写** —— 搜索本身不区分大小写
  const regex = new RegExp(`(${pattern})`, 'gi')

  return escaped.replace(regex, '<mark>$1</mark>')
}
