/**
 * 博客模块的常量
 *
 * ⚠️ **放这里而不是 `<script setup>` 里** ——
 *    `<script setup>` 不能有 `export` 语句（编译期直接报错）。
 *    需要被外部 import 的常量必须单独放一个 .ts 文件。
 */

/**
 * 批量操作的文章数上限
 *
 * ⚠️ **与后端的 40008 阈值一致** —— 前端禁用提交是预防，
 *    后端的报错是兜底。两边都要有。
 */
export const BATCH_ARTICLE_LIMIT = 100
