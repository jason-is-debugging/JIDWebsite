/** 首页聚合区块的响应包装 —— 后端按站点配置已定好条数 */

export interface HomeAggregateResponse<TItem> {
  items: TItem[]
}
