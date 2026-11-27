import { describe, it, expect } from 'vitest'
import { resolveLanguage, REGISTERED_LANGUAGES } from '../highlighter'

describe('resolveLanguage', () => {
  it('识别已注册的语言', () => {
    expect(resolveLanguage('rust')).toBe('rust')
    expect(resolveLanguage('python')).toBe('python')
    expect(resolveLanguage('typescript')).toBe('typescript')
  })

  it('识别别名', () => {
    expect(resolveLanguage('js')).toBe('javascript')
    expect(resolveLanguage('ts')).toBe('typescript')
    expect(resolveLanguage('py')).toBe('python')
    expect(resolveLanguage('sh')).toBe('bash')
    expect(resolveLanguage('yml')).toBe('yaml')
    expect(resolveLanguage('md')).toBe('markdown')
  })

  it('大小写不敏感', () => {
    expect(resolveLanguage('RUST')).toBe('rust')
    expect(resolveLanguage('Rust')).toBe('rust')
  })

  it('fence info 带额外信息时取第一段', () => {
    expect(resolveLanguage('rust ignore')).toBe('rust')
    expect(resolveLanguage('rust{1,3}')).toBe('rust')
    expect(resolveLanguage('rust title="x"')).toBe('rust')
  })

  it('未注册的语言返回 null —— 不 fallback 到自动识别', () => {
    expect(resolveLanguage('brainfuck')).toBeNull()
    expect(resolveLanguage('toml')).toBeNull()
  })

  it('空值返回 null', () => {
    expect(resolveLanguage('')).toBeNull()
    expect(resolveLanguage(null)).toBeNull()
    expect(resolveLanguage(undefined)).toBeNull()
    expect(resolveLanguage('   ')).toBeNull()
  })

  it('注册清单里没有重复项', () => {
    expect(new Set(REGISTERED_LANGUAGES).size).toBe(REGISTERED_LANGUAGES.length)
  })
})
