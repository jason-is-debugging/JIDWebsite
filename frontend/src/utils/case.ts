/**
 * 键名风格转换 —— 契约 §1.8 硬性裁决
 *
 * 后端一律返回 snake_case，前端在 api/ 层边界转成 camelCase。
 * 组件、store、Pinia state 内部一律 camelCase。
 *
 * **三条硬规则**（踩了就会静默出错）：
 *
 * 1. **只转键名，不转值。**
 *    `about_md` 正文里写了 `some_var_name`，值必须原样保留。
 *    所以绝不能用正则替换字符串内容。
 *
 * 2. **必须递归。**
 *    `home.show_blog` 这种嵌套对象、`social_links[].sort_order` 这种数组元素都要转。
 *
 * 3. **`errors[].field` 不转。**
 *    它是后端校验的原始点号路径（`social_links[2].url`），
 *    转成 camelCase 后就与后端路径对不上，字段级高亮会**静默失效**。
 */

/** 单词分隔符：下划线、连字符、空白 */
const SEPARATOR = /[_\-\s]+/

/** 首字母大写 */
function capitalize(word: string): string {
  return word.charAt(0).toUpperCase() + word.slice(1)
}

/**
 * snake_case → camelCase
 *
 * 只处理单个键名。已经是 camelCase 的键名原样返回。
 */
export function toCamelCaseKey(key: string): string {
  if (!key.includes('_') && !key.includes('-')) return key
  const parts = key.split(SEPARATOR).filter(Boolean)
  if (parts.length === 0) return key
  // 首段保持小写开头（已经是的话），后续段首字母大写
  return parts[0] + parts.slice(1).map(capitalize).join('')
}

/**
 * camelCase → snake_case
 *
 * 只处理单个键名。已是 snake_case 的键名原样返回。
 */
export function toSnakeCaseKey(key: string): string {
  // 已经是纯小写（无大写字母），直接返回，避免把 `id` 变成 `i_d`
  if (!/[A-Z]/.test(key)) return key
  return key
    .replace(/([a-z0-9])([A-Z])/g, '$1_$2')
    .replace(/([A-Z]+)([A-Z][a-z])/g, '$1_$2')
    .toLowerCase()
}

/** 判断是不是普通对象（排除数组、null、Date 等） */
function isPlainObject(value: unknown): value is Record<string, unknown> {
  if (typeof value !== 'object' || value === null) return false
  if (Array.isArray(value)) return false
  const proto = Object.getPrototypeOf(value) as object | null
  return proto === Object.prototype || proto === null
}

/**
 * 深度键名转换
 *
 * @param input 任意结构
 * @param convertKey 单个键名的转换函数
 */
function convertKeysDeep(
  input: unknown,
  convertKey: (key: string) => string,
): unknown {
  if (Array.isArray(input)) {
    return input.map((item) => convertKeysDeep(item, convertKey))
  }
  if (isPlainObject(input)) {
    const result: Record<string, unknown> = {}
    for (const [key, value] of Object.entries(input)) {
      result[convertKey(key)] = convertKeysDeep(value, convertKey)
    }
    return result
  }
  // 字符串、数字、null、Date 等原样返回 —— **值不转**
  return input
}

/**
 * 深度 snake_case → camelCase（响应方向）
 *
 * 只转键名，值原样保留。
 */
export function toCamelCaseKeys<T = unknown>(input: unknown): T {
  return convertKeysDeep(input, toCamelCaseKey) as T
}

/**
 * 深度 camelCase → snake_case（请求方向）
 *
 * 只转键名，值原样保留。
 */
export function toSnakeCaseKeys<T = unknown>(input: unknown): T {
  return convertKeysDeep(input, toSnakeCaseKey) as T
}

/**
 * 转换请求体，但跳过 FormData / URLSearchParams / Blob 等
 *
 * 这类对象的键名由浏览器与服务器约定，不能转。
 */
export function toSnakeCaseBody(body: unknown): unknown {
  if (typeof FormData !== 'undefined' && body instanceof FormData) return body
  if (typeof URLSearchParams !== 'undefined' && body instanceof URLSearchParams) return body
  if (typeof Blob !== 'undefined' && body instanceof Blob) return body
  if (body instanceof ArrayBuffer) return body
  return toSnakeCaseKeys(body)
}
